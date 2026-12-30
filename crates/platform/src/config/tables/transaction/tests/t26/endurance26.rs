use super::*;
use crate::data::SubscriptionUpdate::*;
use std::time::{Duration, Instant};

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
// Every group rolls back to its first transaction. Version alone determines
// the oracle, including snapshots selected concurrently by the file writer.
fn expected(v: u64) -> [Option<u64>; 4] {
    if v == 0 {
        return [None; 4];
    }
    let base = (v - 1) / 4 * 4 + 1;
    let x = Some(base);
    match v - base {
        1 => [Some(v), x, x, x],
        2 => [Some(v); 4],
        _ => [x; 4],
    }
}
fn verify(l: &Pair, v: u64) {
    assert_eq!(l.read(), (v, expected(v)));
}
#[test]
#[ignore = "RS-T26 mixed endurance"]
fn mixed() {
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
    let file = path(&mode);
    let l = Arc::new(open(&file, 8, 32).unwrap());
    let start = Instant::now();
    let end =
        start + Duration::from_secs(std::env::var("SECONDS_PER_MODE").unwrap().parse().unwrap());
    sample(&rt, start);
    let saver = {
        let l = l.clone();
        thread::spawn(move || {
            let mut n = 0;
            while Instant::now() < end {
                let v = l.c.save(&file).unwrap();
                let fresh = open(&file, 8, 32).unwrap();
                verify(&fresh, v);
                assert_eq!(fresh.info().records, 0);
                assert_eq!(
                    fresh.c.commit(&mut l.c.begin()),
                    Err(ConfigError::ForeignInstance)
                );
                n += 1;
                thread::sleep(Duration::from_millis(40));
            }
            fs::remove_file(file).unwrap();
            n
        })
    };
    let mut readers = vec![];
    for cap in [1, 4] {
        let l = l.clone();
        let mut s = l.a.subscribe(NonZeroUsize::new(cap).unwrap()).unwrap();
        s.resync(|_, _| Ok(())).unwrap();
        readers.push(rt.spawn(async move {
            let mut cache = HashMap::new();
            let mut last = 0;
            let mut overflow = 0;
            loop {
                let v = match s.next().await.unwrap() {
                    ResyncRequired => {
                        overflow += 1;
                        cache.clear();
                        s.resync(|k, v| {
                            cache.insert(*k, *v);
                            Ok(())
                        })
                        .unwrap()
                    }
                    Changes { version, keys } => {
                        for k in keys {
                            cache.insert(k, l.a.with_entry(&k, |x| x.copied()).unwrap().unwrap());
                        }
                        version
                    }
                    Closed => panic!(),
                };
                assert!(v > last);
                last = v;
                if cache.contains_key(&3) {
                    break;
                }
                tokio::task::yield_now().await;
            }
            assert_eq!(cache.len(), 3);
            for (k, x) in cache {
                assert_eq!(l.a.with_entry(&k, |v| v.copied()), Ok(Some(x)));
            }
            assert_eq!(overflow > 0, cap == 1);
            println!("cap={cap} overflows={overflow} version={last} converged=true");
            last
        }));
    }
    rt.block_on(async {
        let mut tick = 0;
        let mut v = 0;
        while Instant::now() < end {
            let base = v + 1;
            let mut stale = l.edit(Some(base + 100));
            let mut first = l.edit(Some(base));
            let peer = l.clone();
            let (send, recv) = tokio::sync::oneshot::channel();
            let competing = tokio::spawn(async move {
                recv.await.unwrap();
                peer.c.commit(&mut stale)
            });
            let one = l.c.commit(&mut first).unwrap();
            send.send(()).unwrap();
            let two = competing.await.unwrap();
            assert_eq!(one.version, base);
            assert!(matches!(two, Err(ConfigError::Conflict(_))));
            let mut single = l.c.begin();
            single.edit(&l.a, 1, Some(base + 1)).unwrap();
            assert_eq!(l.c.commit(&mut single).unwrap().changed, 1);
            l.c.commit(&mut l.edit(Some(base + 2))).unwrap();
            probe::FAIL.set(Some(1));
            assert_eq!(l.c.rollback(base), Err(ConfigError::Execution));
            probe::FAIL.set(None);
            verify(&l, base + 2);
            assert_eq!(
                l.c.rollback(base),
                Ok(CommitResult {
                    version: base + 3,
                    changed: 4
                })
            );
            v += 4;
            verify(&l, v);
            let h = l.info();
            assert_eq!((h.records, h.keys), if v == 4 { (4, 13) } else { (8, 26) });
            if start.elapsed().as_secs() / 15 > tick {
                sample(&rt, start);
                tick += 1
            }
            tokio::task::yield_now().await;
        }
        let mut done = l.c.begin();
        done.edit(&l.a, 3, Some(v + 1)).unwrap();
        assert_eq!(l.c.commit(&mut done).unwrap().version, v + 1);
        for reader in readers {
            assert_eq!(
                tokio::time::timeout(Duration::from_secs(5), reader)
                    .await
                    .unwrap()
                    .unwrap(),
                v + 1
            );
        }
        println!(
            "mode={mode} cycles={} conflicts={} injected={} saves={}",
            v / 4,
            v / 4,
            v / 4,
            saver.join().unwrap()
        );
    });
    let deadline = Instant::now() + Duration::from_secs(2);
    while rt.metrics().num_alive_tasks() != 0 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(1));
    }
    sample(&rt, start);
    assert_eq!(rt.metrics().num_alive_tasks(), 0);
}
