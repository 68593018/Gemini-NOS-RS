use super::*;
use std::{
    fs,
    time::{Duration, Instant},
};

fn sample(rt: &tokio::runtime::Runtime, start: Instant) {
    let mem = fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    let stat = fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<_> = stat
        .rsplit_once(") ")
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    let count = |dir| fs::read_dir(dir).unwrap().count();
    println!(
        "seconds={:.3} {} user_ticks={} sys_ticks={} threads={} fd={} live={}",
        start.elapsed().as_secs_f64(),
        mem.lines()
            .filter(|x| x.starts_with("Rss:") || x.starts_with("Pss:"))
            .collect::<Vec<_>>()
            .join(" "),
        fields[11],
        fields[12],
        count("/proc/self/task"),
        count("/proc/self/fd"),
        rt.metrics().num_alive_tasks()
    );
}

use crate::data::SubscriptionUpdate::*;
use std::num::NonZeroUsize;
#[test]
#[ignore = "RS-T25 600s"]
fn endurance() {
    let mode = std::env::var("MODE").unwrap();
    let rt = match mode.as_str() {
        "current" => tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build(),
        "multi" => tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_time()
            .build(),
        _ => panic!(),
    }
    .unwrap();
    let l = Arc::new(lab(8));
    let other = Arc::new(lab(1));
    let start = Instant::now();
    let secs = std::env::var("SECONDS_PER_MODE").unwrap().parse().unwrap();
    let until = start + Duration::from_secs(secs);
    sample(&rt, start);
    let mut readers = vec![];
    for cap in [1, 2, 16, 32] {
        let l = l.clone();
        let mut s = l.a.subscribe(NonZeroUsize::new(cap).unwrap()).unwrap();
        let mut cache = HashMap::new();
        let mut last = s
            .resync(|k, v| {
                cache.insert(*k, *v);
                Ok(())
            })
            .unwrap();
        readers.push(rt.spawn(async move {
            let mut batches = 0;
            let mut overflows = 0;
            loop {
                if cap < 16 {
                    tokio::time::sleep(Duration::from_millis(5)).await
                }
                let v = match s.next().await.unwrap() {
                    Changes { keys, version } => {
                        for k in keys {
                            let (v, x) = l.read(k).unwrap();
                            assert!(v >= version);
                            cache.insert(k, x.unwrap());
                        }
                        batches += 1;
                        version
                    }
                    ResyncRequired => {
                        overflows += 1;
                        cache.clear();
                        s.resync(|k, v| {
                            cache.insert(*k, *v);
                            Ok(())
                        })
                        .unwrap()
                    }
                    Closed => panic!(),
                };
                assert!(v > last);
                last = v;
                if cache.contains_key(&9) {
                    break;
                }
                tokio::task::yield_now().await;
            }
            for k in 1..=9 {
                assert_eq!(l.read(k), Ok((last, cache.get(&k).copied())))
            }
            assert_eq!(cache.len(), 9);
            println!(
                "cap={cap} batches={batches} overflows={overflows} version={last} converged=true"
            );
            if cap < 16 {
                assert!(overflows > 0)
            } else {
                assert_eq!(overflows, 0)
            }
            last
        }));
    }
    let mut writers = vec![];
    for key in 1..=8 {
        let l = l.clone();
        let other = other.clone();
        writers.push(rt.spawn(async move {
            let mut n = 0u64;
            while Instant::now() < until {
                let mut tx = l.gen_edit(key, Some(n + 2));
                let mut same = l.gen_edit(key, Some(n + 2));
                let mut stale = l.gen_edit(key, Some(n + 3));
                tokio::task::yield_now().await;
                assert_eq!(l.center.commit(&mut tx).unwrap().changed, 3);
                assert_eq!(l.center.commit(&mut same).unwrap().changed, 0);
                assert!(matches!(
                    l.center.commit(&mut stale),
                    Err(ConfigError::Conflict(_))
                ));
                let mut bad = l.center.begin();
                bad.edit(&l.c, key, Some(u64::MAX)).unwrap();
                assert_eq!(
                    l.center.commit(&mut bad),
                    Err(ConfigError::Invalid("reserved"))
                );
                if key == 1 && n.is_multiple_of(64) {
                    let mut sub = other.a.subscribe(NonZeroUsize::MIN).unwrap();
                    sub.resync(|_, _| Ok(())).unwrap();
                    other.center.commit(&mut other.one(1, Some(n + 2))).unwrap();
                    assert!(
                        matches!(sub.next().await.unwrap(),Changes{version,..} if version==n/64+1)
                    );
                    assert_eq!(other.b.with_entry(&1, |v| v.copied()), Ok(Some(1)));
                    let f = lab(1);
                    let mut s = f.a.subscribe(NonZeroUsize::MIN).unwrap();
                    s.resync(|_, _| Ok(())).unwrap();
                    probe::FAIL.set(Some(1));
                    probe::UNDO.set(true);
                    assert_eq!(
                        f.center.commit(&mut f.one(1, Some(2))),
                        Err(ConfigError::UndoFailed)
                    );
                    probe::FAIL.set(None);
                    probe::UNDO.set(false);
                    assert!(matches!(s.next().await, Err(ConfigError::Unavailable)));
                }
                n += 1;
            }
            n
        }));
    }
    rt.block_on(async {
        let mut tick=0;
        while writers.iter().any(|w| !w.is_finished()) {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if start.elapsed().as_secs()/15 > tick {
                sample(&rt,start);
                tick+=1;
            }
        }
        let mut commits=0;
        for w in writers { commits+=w.await.unwrap() }
        let version = l.center.commit(&mut l.gen_edit(9,Some(42))).unwrap().version;
        assert_eq!(version,commits+1);
        for r in readers {
            let result=tokio::time::timeout(Duration::from_secs(5),r).await.unwrap();
            assert_eq!(result.unwrap(),version);
        }
        println!(
            "mode={mode} commits={commits} conflicts={commits} idempotent={commits} rejected={commits}"
        );
    });
    assert!(!l.center.instance.subscribers.active() && !other.center.instance.subscribers.active());
    // JoinHandle completion can precede the worker's task accounting.
    let deadline = Instant::now() + Duration::from_secs(2);
    while rt.metrics().num_alive_tasks() != 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(1));
    }
    sample(&rt, start);
    assert_eq!(rt.metrics().num_alive_tasks(), 0);
}
