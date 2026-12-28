//! Standalone release acceptance probe. See stress.sh for the isolated build.
use SubscriptionUpdate::*;
use nos_platform::data::*;
use std::{
    num::NonZeroUsize,
    thread,
    time::{Duration, Instant},
};

struct Rows;
impl TableSpec for Rows {
    type Key = usize;
    type Entry = u64;
    const NAME: &'static str = "acceptance";
}
fn slot(r: &ReadHandle<Rows>, cap: usize) -> Subscription<Rows> {
    r.subscribe(NonZeroUsize::new(cap).unwrap()).unwrap()
}
// Each complete 256-operation batch touches all 16 keys in order.
fn snapshot(s: &mut Subscription<Rows>) -> u64 {
    let mut seen = [None; 16];
    let v = s
        .resync(|k, x| assert!(seen[*k].replace(*x).is_none()))
        .unwrap();
    assert_eq!(v % 256, 0);
    for (k, x) in seen.into_iter().enumerate() {
        assert_eq!(x, (v > 0).then(|| v - 15 + k as u64));
    }
    v
}
fn hot(seconds: u64, readers: usize) {
    let (mut w, r) = share_table(Table::<Rows>::new());
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .build()
        .unwrap();
    let tasks: Vec<_> = (0..readers)
        .map(|_| {
            let mut s = slot(&r, 16);
            let mut last = snapshot(&mut s);
            let read = r.clone();
            rt.spawn(async move {
                let mut count = 0;
                loop {
                    match s.next().await.unwrap() {
                        Changes { keys, version } => {
                            assert_eq!(keys.len(), 16);
                            assert!(version > last && version % 256 == 0);
                            let mut values = [0; 16];
                            let current = read
                                .with_entries(&keys.into_iter().collect::<Vec<_>>(), |k, x| {
                                    values[*k] = *x.unwrap()
                                })
                                .unwrap();
                            assert!(current >= version);
                            for (k, x) in values.into_iter().enumerate() {
                                assert_eq!(x, current - 15 + k as u64)
                            }
                            last = version;
                            count += 1;
                        }
                        Closed => return (last, count),
                        _ => panic!("unexpected overflow"),
                    }
                }
            })
        })
        .collect();
    let registrar = (readers > 1).then(|| {
        let reader = r.clone();
        thread::spawn(move || {
            let mut n = 0;
            loop {
                let mut transient = slot(&reader, 16);
                let v = snapshot(&mut transient);
                match tokio_next(&mut transient) {
                    Changes { version, keys } => {
                        assert!(version > v);
                        assert_eq!(keys.len(), 16);
                        n += 1;
                    }
                    Closed => return n,
                    _ => panic!(),
                }
            }
        })
    });
    let start = Instant::now();
    let mut total = 0;
    let mut tick = 5;
    while start.elapsed() < Duration::from_secs(seconds) {
        let ops = (0..256)
            .map(|i| Mutation::Upsert(i % 16, total + i as u64 + 1))
            .collect();
        w.apply_batch(ops).unwrap();
        total += 256;
        if start.elapsed().as_secs() >= tick {
            let status = std::fs::read_to_string("/proc/self/status").unwrap();
            println!(
                "t={tick} total={total} {}",
                status.lines().find(|s| s.starts_with("VmRSS:")).unwrap()
            );
            tick += 5;
        }
    }
    drop(w);
    for t in tasks {
        let (last, count) = rt.block_on(t).unwrap();
        assert_eq!(last, total);
        assert!(count > 0);
        println!("closed last={last} sets={count}");
    }
    if let Some(t) = registrar {
        let n = t.join().unwrap();
        assert!(n > 0);
        println!("registration cycles={n}");
    }
}
fn tokio_next(s: &mut Subscription<Rows>) -> SubscriptionUpdate<usize> {
    thread_local! {static RT:tokio::runtime::Runtime=tokio::runtime::Builder::new_current_thread().build().unwrap();}
    RT.with(|rt| rt.block_on(s.next()).unwrap())
}
fn staggered() {
    let (mut w, r) = share_table(Table::<Rows>::new());
    let [mut a, mut b, mut fast] = [1, 2, 3].map(|c| slot(&r, c));
    for s in [&mut a, &mut b, &mut fast] {
        snapshot(s);
    }
    for round in 0..20000u64 {
        let v = round * 3;
        for k in 0..3 {
            w.upsert(k, v + k as u64 + 1).unwrap();
            assert!(
                matches!(tokio_next(&mut fast),Changes{keys,version} if keys.len()==1 && keys.contains(&k) && version==v+k as u64+1)
            );
            if k == 1 {
                assert!(matches!(tokio_next(&mut a), ResyncRequired));
                let mut seen = [None; 3];
                assert_eq!(a.resync(|k, x| seen[*k] = Some(*x)).unwrap(), v + 2);
                assert_eq!(seen, [Some(v + 1), Some(v + 2), (v > 0).then_some(v)]);
            }
        }
        assert!(matches!(tokio_next(&mut b), ResyncRequired));
        assert!(
            matches!(tokio_next(&mut a),Changes{keys,version} if keys.len()==1 && keys.contains(&2) && version==v+3)
        );
        let mut seen = [0; 3];
        assert_eq!(b.resync(|k, x| seen[*k] = *x).unwrap(), v + 3);
        assert_eq!(seen, [v + 1, v + 2, v + 3]);
    }
    drop(w);
    for s in [&mut a, &mut b, &mut fast] {
        assert!(matches!(tokio_next(s), Closed));
    }
    println!("staggered rounds=20000 full=40000 fast=60000");
}
fn main() {
    staggered();
    for n in [1, 4] {
        println!("hot readers={n}");
        hot(30, n);
    }
}
