//! Same key space, write batch and timing points across backends.
use super::*;
use std::{
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
fn emit(op: &str, mut samples: Vec<u64>, ns: u128) {
    samples.sort_unstable();
    let n = samples.len();
    assert!(n > 0);
    let q = |p: usize| samples[(p * n).div_ceil(1000) - 1];
    println!(
        "{op},{n},{ns},{:.1},{},{},{},{},{}",
        n as f64 * 1e9 / ns as f64,
        q(500),
        q(950),
        q(990),
        q(999),
        q(1000)
    );
}
const END: u64 = 3000;
pub fn run(count: usize, backend: &str, path: &str) {
    if backend == "sync" {
        return overlap(count, path);
    }
    let mut tables = Tables::new();
    macro_rules! start {
        ($storage:expr,$method:ident) => {{
            let mut t = $storage;
            for i in 0..10000 {
                t.insert(Net::host(i), 0);
            }
            let w = tables.$method::<Nets<32>, _>(t).unwrap();
            launch(tables, w, count, backend, path);
        }};
    }
    match backend {
        "hash" => start!(HashMap::new(), create_with),
        "tree" => start!(BTreeMap::new(), create_ordered),
        "trie" => start!(PatriciaTrie::default(), create_ordered_prefix),
        _ => panic!(),
    }
}
fn launch<B: Storage<Key = Net<32>, Entry = u64>>(
    mut t: Tables,
    mut w: WriteHandle<Nets<32>, B>,
    count: usize,
    backend: &str,
    path: &str,
) {
    let a = t.require::<Nets<32>>();
    let b = (backend != "hash").then(|| t.require_ordered::<Nets<32>>());
    let c = (backend == "trie").then(|| t.require_prefix::<Nets<32>>());
    let p = t.prepare().unwrap();
    let subs = if matches!(path, "mixed" | "ack") {
        4
    } else {
        0
    };
    let gate = Arc::new(Barrier::new(count + subs + 1));
    let done = Arc::new(AtomicBool::new(false));
    let mut jobs = vec![];
    for i in 0..count + subs {
        let gate = gate.clone();
        let done = done.clone();
        let r = p.reader(&a).unwrap();
        let o = b.as_ref().map(|x| p.reader(x).unwrap());
        let f = c.as_ref().map(|x| p.reader(x).unwrap());
        let path = path.to_owned();
        jobs.push(thread::spawn(move || {
            let mut reads = vec![];
            let mut holds = vec![];
            if i >= count {
                let mut s = r.subscribe(Size::new(64).unwrap()).unwrap();
                assert_eq!(s.resync(|_, _| {}), Ok(0));
                tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap()
                    .block_on(async {
                        gate.wait();
                        let mut last = 0;
                        loop {
                            let tick = Instant::now();
                            match s.next().await.unwrap() {
                                SubscriptionUpdate::Changes { keys, version } => {
                                    assert_eq!(keys.len(), 64);
                                    assert!(version > last && version % 64 == 0);
                                    last = version;
                                    reads.push(tick.elapsed().as_nanos() as u64);
                                }
                                SubscriptionUpdate::Closed => break,
                                _ => panic!(),
                            }
                        }
                        assert_eq!(last, END * 64);
                    });
                return (reads, holds);
            }
            let mut s = (path == "resync").then(|| r.subscribe(Size::MIN).unwrap());
            let size = path
                .trim_start_matches(|c: char| c.is_alphabetic())
                .parse()
                .ok()
                .and_then(Size::new);
            let root = Net::new(0, 20);
            let hi = root.last();
            let bounds = if path.starts_with("sub") {
                (Excluded(&root), Included(&hi))
            } else {
                (Unbounded, Unbounded)
            };
            let mut last = 0;
            gate.wait();
            loop {
                let tick = Instant::now();
                if let Some(limit) = size {
                    let mut epoch = None;
                    let mut seen = 0;
                    let page = o
                        .as_ref()
                        .unwrap()
                        .page(bounds, None, limit, |k, v| {
                            assert_eq!(*k, Net::host(seen));
                            if seen < 64 {
                                assert_eq!(*epoch.get_or_insert(*v), *v);
                            }
                            seen += 1;
                            if path.starts_with("slow") {
                                for _ in 0..16 {
                                    black_box(v);
                                }
                            }
                        })
                        .unwrap();
                    assert_eq!(page.count, limit.get());
                } else if let Some(s) = s.as_mut() {
                    let mut epoch = None;
                    let mut rows = 0;
                    let version = s
                        .resync(|k, v| {
                            if *k < Net::host(64) {
                                assert_eq!(*epoch.get_or_insert(*v), *v);
                            }
                            rows += 1;
                        })
                        .unwrap();
                    assert_eq!(rows, 10000);
                    assert_eq!(version, epoch.unwrap() * 64);
                    assert!(version >= last);
                    last = version;
                } else if path == "lpm" {
                    f.as_ref()
                        .unwrap()
                        .longest_match(&Net::host(0), |v| assert!(v.is_some()))
                        .unwrap();
                } else {
                    assert!(r.with_entry(&Net::host(0), |v| v.is_some()).unwrap());
                }
                reads.push(tick.elapsed().as_nanos() as u64);
                holds.push(read_time());
                if done.load(Ordering::Acquire) {
                    break;
                }
                thread::yield_now();
            }
            (reads, holds)
        }));
    }
    let (mut waits, mut writes) = (vec![], vec![]);
    gate.wait();
    metrics::profile();
    let start = Instant::now();
    for epoch in 1..=END {
        let ops = (0..64)
            .map(|j| Mutation::Update(Net::host(j), epoch))
            .collect();
        let tick = Instant::now();
        black_box(w.apply_batch(ops).unwrap());
        writes.push(tick.elapsed().as_nanos() as u64);
        waits.push(metrics::profile()[0]);
        thread::yield_now();
    }
    done.store(true, Ordering::Release);
    drop(w);
    let (mut reads, mut holds, mut ack) = (vec![], vec![], vec![]);
    for (i, j) in jobs.into_iter().enumerate() {
        let (r, h) = j.join().unwrap();
        assert!(!r.is_empty());
        if i < count {
            reads.extend(r);
            holds.extend(h);
        } else {
            ack.extend(r);
        }
    }
    let ns = start.elapsed().as_nanos();
    emit("write", writes, ns);
    emit("wait", waits, ns);
    if count > 0 {
        emit("read", reads, ns);
        emit("held", holds, ns);
    }
    if subs > 0 {
        emit("ack", ack, ns);
    }
}

// Trigger one write at the first callback, without waiting for it under the lock.
fn overlap(n: usize, path: &str) {
    use std::sync::mpsc::sync_channel;
    let mut t = Tables::new();
    let h: HashMap<_, _> = (0..n as u64).map(|i| (i, [0u8; 16])).collect();
    let mut w = t.create_with::<Rows<16>, _>(h).unwrap();
    let a = t.require::<Rows<16>>();
    let r = t.prepare().unwrap().reader(&a).unwrap();
    let mut s = r.subscribe(Size::MIN).unwrap();
    let (start, go) = sync_channel(1);
    let (finish, ack) = sync_channel(1);
    let worker = thread::spawn(move || {
        metrics::profile();
        for epoch in go {
            w.upsert(0, [epoch; 16]).unwrap();
            finish.send(metrics::profile()[0]).unwrap();
        }
    });
    let mut holds = vec![];
    let mut waits = vec![];
    let mut dst = Vec::with_capacity(n);
    let clock = Instant::now();
    for epoch in 0..32u8 {
        let mut rows = 0;
        dst.clear();
        let v = s
            .resync(|k, v| {
                if rows == 0 {
                    start.try_send(epoch + 1).unwrap();
                }
                if *k == 0 {
                    assert_eq!(v[0], epoch);
                }
                if path == "copy" {
                    dst.push(*v);
                } else {
                    black_box(v[0]);
                }
                rows += 1;
            })
            .unwrap();
        holds.push(read_time());
        assert_eq!((v, rows), (u64::from(epoch), n));
        if path == "copy" {
            assert_eq!(black_box(&dst).len(), n);
        }
        waits.push(ack.recv().unwrap());
    }
    drop(start);
    worker.join().unwrap();
    let ns = clock.elapsed().as_nanos();
    assert_eq!(s.resync(|_, _| {}), Ok(32));
    emit("held", holds, ns);
    emit("wait", waits, ns);
}
