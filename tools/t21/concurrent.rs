use super::*;
use std::sync::{
    Arc, Barrier,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
fn emit(op: &str, mut samples: Vec<u64>, ns: u128) {
    samples.sort_unstable();
    let n = samples.len();
    let q = |p: usize| samples[(n * p).div_ceil(1000) - 1];
    println!(
        "{op},{n},{ns},{:.1},{},{},{},{}",
        1e9 * n as f64 / ns as f64,
        q(500),
        q(950),
        q(990),
        q(999)
    );
}
pub fn run(count: usize, path: &str) {
    const END: u64 = 3000;
    let mut t = Trie::<32>::default();
    for i in 0..10000 {
        t.insert(Net::host(i), 0);
    }
    let mut tables = Tables::new();
    let mut w = tables.create_ordered_prefix::<Nets<32>, _>(t).unwrap();
    let a = tables.require_ordered::<Nets<32>>();
    let b = tables.require_prefix::<Nets<32>>();
    let p = tables.prepare().unwrap();
    let gate = Arc::new(Barrier::new(count + 1));
    let done = Arc::new(AtomicBool::new(false));
    let mut tasks = vec![];
    for _ in 0..count {
        let (gate, done, r, f, path) = (
            gate.clone(),
            done.clone(),
            p.reader(&a).unwrap(),
            p.reader(&b).unwrap(),
            path.to_owned(),
        );
        tasks.push(thread::spawn(move || {
            let mut reads = vec![];
            let mut holds = vec![];
            if path == "sub" {
                let mut sub = r.subscribe(Size::new(64).unwrap()).unwrap();
                sub.resync(|_, _| {}).unwrap();
                tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap()
                    .block_on(async {
                        gate.wait();
                        let mut last = 0;
                        loop {
                            let start = Instant::now();
                            match sub.next().await.unwrap() {
                                SubscriptionUpdate::Closed => break,
                                SubscriptionUpdate::Changes { keys, version } => {
                                    assert_eq!(keys.len(), 64);
                                    assert!(version > last && version % 64 == 0);
                                    last = version;
                                    reads.push(start.elapsed().as_nanos() as u64);
                                }
                                _ => panic!(),
                            }
                        }
                        assert_eq!(last, END * 64);
                    });
            } else {
                let root = Net::new(0, 20);
                let hi = root.last();
                let bounds = if path.starts_with("sub") {
                    (Excluded(&root), Included(&hi))
                } else {
                    (Unbounded, Unbounded)
                };
                let size = path
                    .trim_start_matches(|c: char| c.is_alphabetic())
                    .parse::<usize>()
                    .ok()
                    .and_then(Size::new);
                gate.wait();
                loop {
                    let start = Instant::now();
                    if let Some(width) = size {
                        let mut epoch = None;
                        let page = r
                            .page(bounds, None, width, |k, v| {
                                if *k < Net::host(64) {
                                    assert_eq!(*epoch.get_or_insert(*v), *v)
                                }
                            })
                            .unwrap();
                        assert_eq!(page.count, width.get());
                    } else {
                        f.longest_match(&Net::host(0), |v| assert!(v.is_some()))
                            .unwrap();
                    }
                    reads.push(start.elapsed().as_nanos() as u64);
                    holds.push(nos_platform::data::read_time());
                    if done.load(Ordering::Acquire) {
                        break;
                    }
                    thread::yield_now();
                }
            }
            (reads, holds)
        }));
    }
    let (mut waits, mut writes) = (vec![], vec![]);
    gate.wait();
    metrics::profile();
    let start = Instant::now();
    for i in 1..=END {
        let ops = (0..64).map(|j| Mutation::Update(Net::host(j), i)).collect();
        let tick = Instant::now();
        black_box(w.apply_batch(ops).unwrap());
        writes.push(tick.elapsed().as_nanos() as u64);
        waits.push(metrics::profile()[0]);
        thread::yield_now();
    }
    done.store(true, Ordering::Release);
    drop(w);
    let ns = start.elapsed().as_nanos();
    let (mut reads, mut holds) = (vec![], vec![]);
    for t in tasks {
        let (r, h) = t.join().unwrap();
        assert!(!r.is_empty());
        reads.extend(r);
        holds.extend(h);
    }
    emit("consumer", reads, ns);
    emit("write", writes, ns);
    emit("wait", waits, ns);
    if !holds.is_empty() {
        emit("read-held", holds, ns)
    }
}
