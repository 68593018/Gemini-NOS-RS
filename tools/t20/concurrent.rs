//! Measure single-writer lock acquisition with the existing bench-profile counters.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::{runtime::Builder, sync::Barrier, task::yield_now};
const EPOCHS: u64 = 3000;
const KEYS: u64 = 64;
pub fn run(mode: &str, count: usize, path: &str) {
    let rt = if mode == "current" {
        Builder::new_current_thread().build()
    } else {
        Builder::new_multi_thread().worker_threads(2).build()
    }
    .unwrap();
    rt.block_on(async {
        let mut t = Tables::new();
        let req = t.require_ordered::<Rows>();
        let mut w = t
            .create_ordered::<Rows, _>((0..10000).map(|k| (k, [0])).collect::<Tree>())
            .unwrap();
        let r = t.prepare().unwrap().reader(&req).unwrap();
        let gate = Arc::new(Barrier::new(count + 1));
        let done = Arc::new(AtomicBool::new(false));
        let mut tasks = vec![];
        for _ in 0..count {
            let (gate, done, r) = (gate.clone(), done.clone(), r.clone());
            let path = path.to_string();
            tasks.push(tokio::spawn(async move {
                let mut samples = Vec::new();
                if path == "sub" {
                    let mut sub = r.subscribe(Size::new(KEYS as usize).unwrap()).unwrap();
                    assert_eq!(sub.resync(|_, _| {}), Ok(0));
                    let mut last = 0;
                    gate.wait().await;
                    loop {
                        let start = Instant::now();
                        match sub.next().await.unwrap() {
                            SubscriptionUpdate::Closed => break,
                            SubscriptionUpdate::Changes { keys, version } => {
                                samples.push(start.elapsed().as_nanos() as u64);
                                assert!(version > last && version % KEYS == 0);
                                assert_eq!(keys.len(), KEYS as usize);
                                assert!(keys.iter().all(|k| *k < KEYS));
                                last = version;
                            }
                            _ => panic!("unexpected overflow"),
                        }
                    }
                    assert_eq!(last, KEYS * EPOCHS);
                } else {
                    let width = match path.as_str() {
                        "point" => 0,
                        "page64" => 64,
                        "page1024" => 1024,
                        _ => unreachable!(),
                    };
                    let mut prior = 0;
                    gate.wait().await;
                    loop {
                        let start = Instant::now();
                        let epoch = if width == 0 {
                            r.with_entry(&0, |v| v.unwrap()[0]).unwrap()
                        } else {
                            let mut epoch = None;
                            let p = r
                                .page(
                                    (Unbounded, Unbounded),
                                    None,
                                    Size::new(width).unwrap(),
                                    |&k, &[v]| {
                                        if k < KEYS {
                                            assert_eq!(*epoch.get_or_insert(v), v);
                                        } else {
                                            assert_eq!(v, 0);
                                        }
                                    },
                                )
                                .unwrap();
                            assert_eq!(p.count, width);
                            epoch.unwrap()
                        };
                        samples.push(start.elapsed().as_nanos() as u64);
                        assert!(epoch >= prior && epoch <= EPOCHS);
                        prior = epoch;
                        if done.load(Ordering::Acquire) {
                            break;
                        }
                        yield_now().await;
                    }
                }
                samples
            }));
        }
        gate.wait().await;
        let mut waits = Vec::new();
        let mut writes = Vec::new();
        let mut held = Vec::new();
        metrics::profile();
        let start = Instant::now();
        for epoch in 1..=EPOCHS {
            let ops = (0..KEYS).map(|k| Mutation::Update(k, [epoch])).collect();
            let tick = Instant::now();
            black_box(w.apply_batch(ops).unwrap());
            writes.push(tick.elapsed().as_nanos() as u64);
            let p = metrics::profile();
            waits.push(p[0]);
            held.push(p[1]);
            yield_now().await;
        }
        let elapsed = start.elapsed().as_nanos();
        done.store(true, Ordering::Release);
        drop(w);
        let mut reads = Vec::new();
        for task in tasks {
            let samples = task.await.unwrap();
            assert!(!samples.is_empty());
            reads.extend(samples);
        }
        assert_eq!(r.version(), Ok(KEYS * EPOCHS));
        assert_eq!(r.with_entry(&0, |v| v.unwrap()[0]), Ok(EPOCHS));
        emit("write-batch", writes.len(), elapsed, writes);
        for (label, times) in [("wait", waits), ("held", held), ("consumer", reads)] {
            emit(
                label,
                times.len(),
                times.iter().map(|v| *v as u128).sum(),
                times,
            );
        }
    });
}
