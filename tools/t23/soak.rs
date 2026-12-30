use super::*;
use std::{
    fs,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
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

#[test]
#[ignore = "Linux timed stability run"]
fn stability() {
    let mode = std::env::var("MODE").unwrap();
    let secs: u64 = std::env::var("SECONDS_PER_MODE").unwrap().parse().unwrap();
    let rt = match mode.as_str() {
        "current" => tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build(),
        "multi" => tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_time()
            .build(),
        _ => panic!("mode"),
    }
    .unwrap();
    let (mut center, ports, routes) = setup(1000);
    let (foreign, other, _) = setup(1);
    let mut updates = center
        .writers
        .remove(&TypeId::of::<Ports>())
        .unwrap()
        .downcast::<WriteHandle<Ports>>()
        .unwrap();
    let center = Arc::new(center);
    let ports = Arc::new(ports);
    let routes = Arc::new(routes);
    let other = Arc::new(other);
    let stop = Arc::new(AtomicBool::new(false));
    let start = Instant::now();
    sample(&rt, start);
    let mut total = 0;
    let mut changed = 0;
    std::thread::scope(|scope| {
        let updater = scope.spawn(|| {
            let mut value = 1;
            while !stop.load(Relaxed) && start.elapsed().as_secs() < secs + 5 {
                value += 1;
                updates.upsert(1, value).unwrap();
                std::thread::sleep(Duration::from_micros(500));
            }
            value
        });
        for (i, n) in [1, 4, 16, 32].into_iter().enumerate() {
            let until = start + Duration::from_millis(secs * 250 * (i as u64 + 1));
            let mut jobs = Vec::new();
            for id in 0..n {
                let (c, t, r, x) = (center.clone(), ports.clone(), routes.clone(), other.clone());
                jobs.push(rt.spawn(async move {
                    let mut count = 0u64;
                    let v = u64::MAX - id;
                    while Instant::now() < until {
                        for _ in 0..64 {
                            let mut a = c.begin();
                            let before = read(&a, &t, 1).unwrap();
                            a.edit(&t, 1, Some(v)).unwrap();
                            a.edit(&r, 1, Some(v - 100)).unwrap();
                            a.edit(&t, 2, None).unwrap();
                            if count.is_multiple_of(64) {
                                tokio::task::yield_now().await;
                            }
                            assert_eq!(a.edit(&x, 1, None), Err(ConfigError::ForeignInstance));
                            assert_eq!(read(&a, &r, 1), Some(v - 100));
                            assert_eq!(read(&a, &t, 1), Some(v));
                            assert_eq!(read(&a, &t, 2), None);
                            assert_eq!(a.len(), 3);
                            assert!(t.with_entry(&1, |e| *e.unwrap()).unwrap() >= before);
                            assert_eq!(x.with_entry(&1, |e| e.copied()), Ok(Some(1)));
                            a.cancel();
                            count += 1;
                        }
                        tokio::task::yield_now().await;
                    }
                    count
                }));
            }
            rt.block_on(async {
                while jobs.iter().any(|job| !job.is_finished()) {
                    if start.elapsed().as_millis() / 15000 > changed {
                        sample(&rt, start);
                        changed += 1;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                for job in jobs {
                    let count = job.await.unwrap();
                    assert!(count > 0);
                    total += count;
                }
            });
            println!(
                "mode={mode} candidates={n} created={total} edits={} cancelled={total}",
                total * 3
            );
            sample(&rt, start);
        }
        stop.store(true, Relaxed);
        let last = updater.join().unwrap();
        assert!(last > 1);
        assert_eq!(ports.reader.version(), Ok(last - 1));
        for k in 1..=1000 {
            assert_eq!(
                ports.reader.get_cloned(&k),
                Ok(Some(if k == 1 { last } else { k }))
            );
        }
        assert_eq!(ports.reader.len(), Ok(1000));
        assert_eq!(routes.reader.version(), Ok(0));
        assert_eq!(read(&foreign.begin(), &other, 1), Some(1));
        println!("running_verified last={last}");
    });
    sample(&rt, start);
    assert_eq!(rt.metrics().num_alive_tasks(), 0);
}
