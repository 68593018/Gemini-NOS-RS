use super::*;
use nos_platform::data::{PublicSubscription, SubscriptionUpdate::*};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

async fn verify<S: TableSpec<Key = Prefix>>(
    s: &mut PublicSubscription<S>,
    version: u64,
    keys: &HashSet<Prefix>,
) {
    assert!(
        matches!(s.next().await.unwrap(),Changes{keys:seen,version:v} if &seen==keys && v==version)
    );
}
pub fn run(mode: &str, seconds: u64) {
    let runtime = if mode == "current" {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    } else {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .unwrap()
    };
    runtime.block_on(async {
        let (mut rw, r) = nos_route::create_rib();
        let (mut fw, f) = nos_forwarding::create_fib();
        let mut rs = r.ordered().subscribe(size(64)).unwrap();
        let mut fs = f.ordered().subscribe(size(64)).unwrap();
        rs.resync(|_, _| panic!()).unwrap();
        fs.resync(|_, _| panic!()).unwrap();
        let done = Arc::new(AtomicBool::new(false));
        let mut tasks = vec![];
        for i in 0..4 {
            let (r, f, stop) = (r.clone(), f.clone(), done.clone());
            tasks.push(tokio::spawn(async move {
                let mut reads = 0;
                while !stop.load(Ordering::Acquire) {
                    let q = key((reads % 4096 * 37 + i) % 4096);
                    for view in [true, false] {
                        let mut prev = None;
                        if view {
                            r.prefixes()
                                .longest_match(&q, |v| {
                                    if let Some((k, e)) = v {
                                        assert_eq!((*k, e.destination), (q, q))
                                    }
                                })
                                .unwrap();
                            r.ordered()
                                .page((Unbounded, Unbounded), Some(&q), size(64), |k, e| {
                                    assert!(*k > q && prev.is_none_or(|p| *k > p));
                                    assert_eq!(e.destination, *k);
                                    prev = Some(*k);
                                })
                                .unwrap();
                        } else {
                            f.prefixes()
                                .longest_match(&q, |v| {
                                    if let Some((k, e)) = v {
                                        assert_eq!((*k, e.path.destination), (q, q))
                                    }
                                })
                                .unwrap();
                            f.ordered()
                                .page((Unbounded, Unbounded), Some(&q), size(64), |k, e| {
                                    assert!(*k > q && prev.is_none_or(|p| *k > p));
                                    assert_eq!(e.path.destination, *k);
                                    prev = Some(*k);
                                })
                                .unwrap();
                        }
                    }
                    reads += 1;
                    tokio::task::yield_now().await;
                }
                reads
            }));
        }
        let start = Instant::now();
        let mut cycle = 0u32;
        let mut oracle = BTreeMap::new();
        let mut version = 0;
        let mut next = 0;
        loop {
            let mut changed = HashSet::new();
            let mut rib = vec![];
            let mut fib = vec![];
            for j in 0..32 {
                let k = key(((cycle * 32 + j) * 7919) % 4096);
                if (cycle / 128) % 3 == 2 {
                    assert!(oracle.remove(&k).is_some());
                    rib.push(Mutation::Remove(k));
                    fib.push(Mutation::Remove(k));
                } else {
                    oracle.insert(k, cycle + 1);
                    rib.push(Mutation::Upsert(k, entry(k, cycle + 1)));
                    fib.push(Mutation::Upsert(k, confirmed(k, cycle + 1)));
                }
                changed.insert(k);
            }
            rw.apply_batch(rib).unwrap();
            fw.apply_batch(fib).unwrap();
            version += 32;
            verify(&mut rs, version, &changed).await;
            verify(&mut fs, version, &changed).await;
            cycle += 1;
            let end = start.elapsed().as_secs() >= seconds;
            if cycle.is_multiple_of(64) || end {
                let mut a = vec![];
                let mut b = vec![];
                let mut reader = r.ordered().subscribe(size(4)).unwrap();
                assert_eq!(
                    reader
                        .resync(|k, e| {
                            assert_eq!(e.destination, *k);
                            a.push((*k, e.next_hop.index))
                        })
                        .unwrap(),
                    version
                );
                assert_eq!(
                    fs.resync(|k, e| {
                        assert_eq!(e.path.destination, *k);
                        b.push((*k, e.path.next_hop.index))
                    })
                    .unwrap(),
                    version
                );
                assert_eq!(a, b);
                assert!(oracle.iter().map(|(k, v)| (*k, *v)).eq(a));
                for (k, v) in &oracle {
                    r.prefixes()
                        .longest_match(k, |x| assert_eq!(x.unwrap().1.next_hop.index, *v))
                        .unwrap();
                    f.prefixes()
                        .longest_match(k, |x| assert_eq!(x.unwrap().1.path.next_hop.index, *v))
                        .unwrap();
                }
            }
            if start.elapsed().as_secs() >= next || end {
                println!(
                    "sample,{},{cycle},{version},{},{}",
                    start.elapsed().as_secs(),
                    oracle.len(),
                    std::fs::read_dir("/proc/self/fd").unwrap().count()
                );
                memory("live");
                next += 30;
            }
            if end {
                break;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        done.store(true, Ordering::Release);
        for t in tasks {
            assert!(t.await.unwrap() > 0);
        }
        drop((rw, fw));
        assert!(matches!(rs.next().await.unwrap(), Closed));
        assert!(matches!(fs.next().await.unwrap(), Closed));
    });
    assert_eq!(runtime.metrics().num_alive_tasks(), 0);
    drop(runtime);
    println!("PASS {mode} {seconds} live=0");
}
