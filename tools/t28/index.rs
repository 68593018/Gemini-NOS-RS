include!("basic.rs");
use nos_platform::data::{PatriciaTrie, Tables};
use std::{
    num::NonZeroUsize,
    ops::Bound::*,
    sync::{
        Barrier,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
fn size(n: usize) -> NonZeroUsize {
    NonZeroUsize::new(n).unwrap()
}
fn timed(name: &str, n: usize, mut f: impl FnMut()) {
    let start = Instant::now();
    for _ in 0..n {
        f();
    }
    metric(name, start.elapsed().as_nanos() / n as u128);
}

fn index<S: TableSpec<Key = Prefix> + 'static>(n: u32, make: fn(Prefix, u32) -> S::Entry)
where
    S::Entry: Send + Sync,
{
    let mut d = Tables::new();
    let mut trie = PatriciaTrie::default();
    for i in 0..n {
        let p = key(i);
        trie.insert(p, make(p, 1));
    }
    let mut w = d.create_ordered_prefix::<S, _>(trie).unwrap();
    let prefix = d.require_prefix::<S>();
    let ordered = d.require_ordered::<S>();
    let tables = d.prepare().unwrap();
    let r = tables.reader(&prefix).unwrap();
    let o = tables.reader(&ordered).unwrap();
    let hit = key(n - 1);
    let miss = key(n);
    timed("lpm_hit", 10000, || {
        r.longest_match(&hit, |v| assert_eq!(v.unwrap().0, &hit))
            .unwrap()
    });
    timed("lpm_miss", 10000, || {
        r.longest_match(&miss, |v| assert!(v.is_none())).unwrap()
    });
    timed("seek", 10000, || {
        o.seek(&hit, |v| assert_eq!(v.unwrap().0, &hit)).unwrap()
    });
    timed("next", 10000, || {
        o.next(&key(n - 2), |v| assert_eq!(v.unwrap().0, &hit))
            .unwrap()
    });
    for sz in [64, 256, 1024] {
        for (pos, i) in [("head", 0), ("mid", n / 2), ("tail", n.saturating_sub(sz))] {
            timed(&format!("page_{pos}_{sz}"), 100, || {
                let mut row = i;
                let page = o
                    .page(
                        (Included(&key(i)), Unbounded),
                        None,
                        size(sz as usize),
                        |k, _| {
                            assert_eq!(*k, key(row));
                            row += 1;
                        },
                    )
                    .unwrap();
                assert_eq!(page.count, sz.min(n - i) as usize);
                assert_eq!(page.last_key, Some(key(row - 1)));
            });
        }
    }
    let default = Prefix::new([0; 4].into(), 0).unwrap();
    let root = Prefix::new(key(0).network(), 8).unwrap();
    let outside = Prefix::new([192, 0, 2, 1].into(), 32).unwrap();
    w.upsert(default, make(default, 1)).unwrap();
    timed("default", 10000, || {
        r.longest_match(&outside, |v| assert_eq!(*v.unwrap().0, default))
            .unwrap()
    });
    for len in 8..32 {
        let p = Prefix::new(miss.network(), len).unwrap();
        w.upsert(p, make(p, 1)).unwrap();
    }
    let most = Prefix::new(miss.network(), 31).unwrap();
    timed("nested", 10000, || {
        r.longest_match(&miss, |v| assert_eq!(*v.unwrap().0, most))
            .unwrap()
    });
    timed("parent", 10000, || {
        r.parent(&miss, |v| assert_eq!(*v.unwrap().0, most))
            .unwrap()
    });
    timed("ancestors", 1000, || {
        let mut cnt = 0;
        r.ancestors(&miss, |_, _| cnt += 1).unwrap();
        assert_eq!(cnt, 25);
    });
    let upper = Prefix::new([10, 255, 255, 255].into(), 32).unwrap();
    // Rendezvous on first callback, while the read lock is held. No sleep.
    for kind in ["descendants", "bounded", "resync"] {
        let gate = Barrier::new(2);
        let mut sub = r.subscribe(size(1)).unwrap();
        thread::scope(|s| {
            let reader = s.spawn(|| {
                let mut cnt = 0;
                let start = Instant::now();
                let mut first = None;
                let mut visit = |_: &Prefix, _: &S::Entry| {
                    if cnt == 0 {
                        first = Some(Instant::now());
                        gate.wait();
                    }
                    cnt += 1;
                };
                match kind {
                    "descendants" => r.descendants(&root, &mut visit).unwrap(),
                    "bounded" => {
                        o.page(
                            (Excluded(&root), Included(&upper)),
                            None,
                            size(64),
                            &mut visit,
                        )
                        .unwrap();
                    }
                    _ => {
                        sub.resync(&mut visit).unwrap();
                    }
                }
                let end = Instant::now();
                assert_eq!(
                    cnt,
                    match kind {
                        "bounded" => 64,
                        "descendants" => n + 23,
                        _ => n + 25,
                    }
                );
                metric(kind, (end - start).as_nanos());
                metric(
                    &format!("{kind}_callback"),
                    (end - first.unwrap()).as_nanos(),
                );
            });
            let val = make(hit, 2);
            gate.wait();
            let start = Instant::now();
            w.upsert(hit, val).unwrap();
            metric(&format!("{kind}_writer"), start.elapsed().as_nanos());
            reader.join().unwrap();
        });
    }
}

fn concurrent() {
    let (mut w, r) = nos_route::create_rib();
    for i in 0..10000 {
        let k = key(i);
        w.insert(k, entry(k, 1)).unwrap();
    }
    for (query, count) in [("lpm", 1), ("lpm", 4), ("page", 4), ("sub", 4)] {
        let done = AtomicBool::new(false);
        let gate = Barrier::new(count + 1);
        let label = format!("{query}_{count}");
        thread::scope(|s| {
            let jobs: Vec<_> = (0..count)
                .map(|_| {
                    s.spawn(|| {
                        let mut sub =
                            (query == "sub").then(|| r.ordered().subscribe(size(128)).unwrap());
                        let mut data = Vec::new();
                        let mut elapsed = 0;
                        let mut reads = 0;
                        let k = key(9000);
                        if let Some(cursor) = sub.as_mut() {
                            cursor.resync(|_, _| {}).unwrap();
                        }
                        gate.wait();
                        while !done.load(Ordering::Acquire) {
                            let start = Instant::now();
                            let mut first = None;
                            match query {
                                "lpm" => r
                                    .prefixes()
                                    .longest_match(&k, |v| assert!(v.is_some()))
                                    .unwrap(),
                                "page" => {
                                    r.ordered()
                                        .page((Included(&k), Unbounded), None, size(256), |_, _| {
                                            first.get_or_insert_with(Instant::now);
                                        })
                                        .unwrap();
                                }
                                _ => {
                                    sub.as_mut()
                                        .unwrap()
                                        .resync(|_, _| {
                                            first.get_or_insert_with(Instant::now);
                                        })
                                        .unwrap();
                                }
                            }
                            let end = Instant::now();
                            reads += 1;
                            if let Some(t) = first {
                                elapsed += (end - t).as_nanos();
                            }
                            if data.len() < 100000 {
                                data.push((end - start).as_nanos());
                            }
                        }
                        (data, reads, elapsed)
                    })
                })
                .collect();
            let mut writes = vec![];
            gate.wait();
            let begin = Instant::now();
            for i in 0..2000 {
                let ops = (0..16)
                    .map(|j| {
                        let p = key((i * 16 + j) % 10000);
                        Mutation::Upsert(p, entry(p, i + 2))
                    })
                    .collect();
                let t = Instant::now();
                w.apply_batch(ops).unwrap();
                writes.push(t.elapsed().as_nanos());
            }
            let dt = begin.elapsed();
            done.store(true, Ordering::Release);
            metric(
                &format!("{label}_rows_s"),
                32_000_000_000_000 / dt.as_nanos(),
            );
            let mut times = vec![];
            let mut total = 0;
            let mut hold = 0;
            for job in jobs {
                let (data, n, t) = job.join().unwrap();
                times.extend(data);
                total += n;
                hold += t;
            }
            if query != "lpm" {
                metric(&format!("{label}_callback"), hold / total);
            }
            for (op, mut d) in [("writer", writes), ("read", times)] {
                d.sort_unstable();
                for q in [50, 95, 99] {
                    metric(&format!("{label}_{op}_p{q}"), d[d.len() * q / 100]);
                }
                metric(&format!("{label}_{op}_max"), *d.last().unwrap());
            }
        });
    }
}

#[path = "mixed.rs"]
mod mixed;
fn main() {
    let mut args = std::env::args().skip(1);
    let kind = args.next().unwrap();
    if kind == "concurrent" {
        concurrent();
        return;
    }
    if kind == "soak" {
        mixed::run(&args.next().unwrap(), args.next().unwrap().parse().unwrap());
        return;
    }
    let n = args.next().unwrap().parse().unwrap();
    match kind.as_str() {
        "rib" => measure::<RibTable, _>(PatriciaTrie::default(), n, entry),
        "fib" => measure::<FibTable, _>(PatriciaTrie::default(), n, confirmed),
        "rib_index" => index::<RibTable>(n, entry),
        "fib_index" => index::<FibTable>(n, confirmed),
        _ => panic!(),
    }
}
