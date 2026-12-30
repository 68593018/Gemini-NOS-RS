//! Built outside the workspace by t22-build.py. Arguments: operation, size, width.
use nos_platform::data::*;
use std::{
    collections::{BTreeMap, HashMap},
    hint::black_box,
    num::NonZeroUsize as Size,
    ops::Bound::*,
    sync::RwLock,
    time::Instant,
};
mod cursor;
#[path = "../t21/key.rs"]
mod key;
use key::*;
#[cfg(profile)]
mod load;

struct Rows<const B: usize>;
impl<const B: usize> TableSpec for Rows<B> {
    type Key = u64;
    type Entry = [u8; B];
    const NAME: &'static str = "rows";
}
fn memory(label: &str) {
    let s = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    let field = |key: &str| {
        s.lines()
            .find(|x| x.starts_with(key))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
    };
    println!(
        "{label},{},{},{},{}",
        field("Rss:"),
        field("Pss:"),
        std::fs::read_dir("/proc/self/task").unwrap().count(),
        std::fs::read_dir("/proc/self/fd").unwrap().count()
    );
}
fn time(label: &str, n: usize, mut op: impl FnMut(usize)) {
    let start = Instant::now();
    for i in 0..n {
        op(i);
    }
    let ns = start.elapsed().as_nanos();
    println!("{label},{n},{ns},{:.3}", ns as f64 / n as f64);
}

#[inline(never)]
fn indirect(callback: &mut dyn FnMut(&u64), x: &u64) {
    black_box(callback)(x)
}
fn dispatch(n: usize) {
    let lock = RwLock::new(42u64);
    time("lock", n, |_| {
        black_box(*black_box(&lock).read().unwrap());
    });
    time("direct", n, |i| {
        black_box(*black_box(&(i as u64)));
    });
    time("dyn", n, |i| {
        indirect(
            &mut |x| {
                black_box(*x);
            },
            black_box(&(i as u64)),
        )
    });
}
fn hash<const B: usize>(n: usize, reverse: bool) {
    let build = || {
        (0..n as u64)
            .map(|x| (x, [x as u8; B]))
            .collect::<HashMap<_, _>>()
    };
    let m = 100000;
    let key = |i: usize| (i as u64 * 2654435761) % n as u64;
    let scans = (1000000 / n).max(3);
    let mut dst = Vec::with_capacity(n);
    memory("empty");
    let h = build();
    memory("full");
    time("sequential", m, |i| {
        black_box(h.get(&((i % n) as u64)).unwrap()[0]);
    });
    time("miss", m, |i| {
        assert!(h.get(&(n as u64 + key(i))).is_none());
    });
    time("native", m, |i| {
        black_box(h.get(&key(i)).unwrap()[0]);
    });
    time("walk", scans, |_| {
        for v in h.values() {
            black_box(v[0]);
        }
    });
    let (_wg, g) = share_table(Table::<Rows<B>, _>::with_storage(h));
    let mut t = Tables::new();
    let _w = t.create_with::<Rows<B>, _>(build()).unwrap();
    let q = t.require::<Rows<B>>();
    let r = t.prepare().unwrap().reader(&q).unwrap();
    let mut a = g.subscribe(Size::MIN).unwrap();
    let mut b = r.subscribe(Size::MIN).unwrap();
    for public in [reverse, !reverse] {
        if public {
            time("public", m, |i| {
                black_box(r.with_entry(&key(i), |v| v.unwrap()[0]).unwrap());
            });
            time("clone", m, |i| {
                black_box(r.get_cloned(&key(i)).unwrap().unwrap());
            });
        } else {
            time("handle", m, |i| {
                black_box(g.with_entry(&key(i), |v| v.unwrap()[0]).unwrap());
            });
        }
        macro_rules! scan {
            ($s:ident,$label:literal) => {
                time($label, scans, |_| {
                    let mut seen = 0;
                    assert_eq!(
                        $s.resync(|_, v| {
                            black_box(v[0]);
                            seen += 1;
                        }),
                        Ok(0)
                    );
                    assert_eq!(seen, n);
                });
                dst.clear();
                dst.resize(n, [0u8; B]);
                time(concat!($label, "-copy"), scans, |_| {
                    dst.clear();
                    assert_eq!($s.resync(|_, v| dst.push(*v)), Ok(0));
                    assert_eq!(black_box(&dst).len(), n);
                });
            };
        }
        if public {
            scan!(b, "resync-public");
        } else {
            scan!(a, "resync-generic");
        }
    }
}
fn fixed(n: usize) {
    memory("start");
    let empty: Vec<_> = (0..n)
        .map(|_| share_table(Table::<Rows<16>>::new()))
        .collect();
    memory("empty-tables");
    let mut t = Tables::new();
    let _w = t.create::<Rows<16>>().unwrap();
    let a = t.require::<Rows<16>>();
    let r = t.prepare().unwrap().reader(&a).unwrap();
    let readers = vec![r.clone(); n];
    memory("readers");
    let subs: Vec<_> = (0..n).map(|_| r.subscribe(Size::MIN).unwrap()).collect();
    memory("subscriptions");
    black_box((empty, readers, subs));
}
fn extra<const W: u16, B: Storage<Key = Net<W>, Entry = u64> + Default>(n: usize) {
    let mut t = B::default();
    for i in 0..n {
        t.insert(Net::host(i as u128), i as u64);
    }
    time("sequential", 50000, |i| {
        assert!(t.contains(&Net::host((i % n) as u128)));
    });
    time("random", 50000, |i| {
        assert!(t.contains(&Net::host(((i * 2654435761) % n) as u128)));
    });
    time("miss", 50000, |i| {
        assert!(!t.contains(&Net::host((n + i) as u128)));
    });
}
fn pages(trie: bool, n: usize) {
    let mut t = Tables::new();
    let a = t.require_ordered::<Nets<32>>();
    let b = trie.then(|| t.require_prefix::<Nets<32>>());
    let mut h = BTreeMap::new();
    let mut p = PatriciaTrie::default();
    for i in 0..n {
        let k = Net::host((2 * i) as u128);
        if trie {
            p.insert(k, 0);
        } else {
            h.insert(k, 0);
        }
    }
    let k = Net::host(n as u128);
    let (_wt, _wh) = if trie {
        let mut w = t.create_ordered_prefix::<Nets<32>, _>(p).unwrap();
        w.remove(&k).unwrap().unwrap();
        (Some(w), None)
    } else {
        let mut w = t.create_ordered::<Nets<32>, _>(h).unwrap();
        w.remove(&k).unwrap().unwrap();
        (None, Some(w))
    };
    // Prefix requests are mandatory only on the trie.
    let prepared = t.prepare().unwrap();
    let o = prepared.reader(&a).unwrap();
    let root = Net::new(0, 11);
    let hi = root.last();
    time("ordered-exact", 50000, |i| {
        assert!(
            o.with_entry(&Net::host(2 * (i % (n / 2)) as u128), |v| v.is_some())
                .unwrap()
        );
    });
    if let Some(b) = b {
        let f = prepared.reader(&b).unwrap();
        time("prefix-exact", 50000, |i| {
            assert!(
                f.with_entry(&Net::host(2 * (i % (n / 2)) as u128), |v| v.is_some())
                    .unwrap()
            );
        });
    }
    for size in [64, 128, 256, 1024] {
        for (label, cursor, start) in [
            ("head", None, 0),
            ("mid", Some(n / 2), n / 2 + 2),
            ("tail", Some(2 * n - 12), 2 * n - 10),
            ("absent", Some(n + 1), n + 2),
            ("deleted", Some(n), n + 2),
            ("end", Some(2 * n - 2), 2 * n),
        ] {
            for sub in [false, true] {
                if sub && !trie {
                    continue;
                }
                let bounds = if sub {
                    (Excluded(&root), Included(&hi))
                } else {
                    (Unbounded, Unbounded)
                };
                let cursor = cursor.map(|x| Net::host(x as u128));
                time(
                    &format!("{}-{label}-{size}", if sub { "sub" } else { "page" }),
                    200,
                    |_| {
                        let mut next = start;
                        let page = o
                            .page(bounds, cursor.as_ref(), Size::new(size).unwrap(), |k, _| {
                                assert_eq!(*k, Net::host(next as u128));
                                next += 2;
                            })
                            .unwrap();
                        assert_eq!(page.count, size.min(n - start / 2));
                        assert_eq!(
                            page.last_key,
                            (page.count != 0).then(|| Net::host((next - 2) as u128))
                        );
                    },
                );
            }
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args[2].parse().unwrap();
    let reverse = args.last().unwrap() == "reverse";
    match args[1].as_str() {
        "cursor" => cursor::run(),
        "hash16" => hash::<16>(n, reverse),
        "hash64" => hash::<64>(n, reverse),
        "hash128" => hash::<128>(n, reverse),
        "hash256" => hash::<256>(n, reverse),
        "tree" => extra::<32, BTreeMap<_, _>>(n),
        "v4" => extra::<32, PatriciaTrie<_, _>>(n),
        "v6" => extra::<128, PatriciaTrie<_, _>>(n),
        "fixed" => fixed(n),
        "dispatch" => dispatch(n),
        "ord" => pages(false, n),
        "prefix" => pages(true, n),
        #[cfg(profile)]
        "load" => load::run(n, &args[3], &args[4]),
        _ => panic!("operation"),
    }
}
