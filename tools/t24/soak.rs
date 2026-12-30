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

#[test]
#[ignore = "RS-T24 timed Linux stability"]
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
    let l = Arc::new(lab(32));
    let other = Arc::new(lab(32));
    let start = Instant::now();
    sample(&rt, start);
    let mut success = 0;
    let mut checks = 0;
    let mut tick = 0;
    for (i, n) in [1, 4, 16, 32].into_iter().enumerate() {
        let until = start + Duration::from_millis(secs * 250 * (i as u64 + 1));
        let mut writers = Vec::new();
        let mut readers = Vec::new();
        for k in 1..=n {
            let (l, f) = (l.clone(), other.clone());
            writers.push(rt.spawn(async move {
                let mut rounds = 0u64;
                let mut value = l.read(k).unwrap().1.unwrap();
                while Instant::now() < until {
                    value += 1;
                    let mut x = l.gen_edit(k, Some(value));
                    let mut same = l.gen_edit(k, Some(value));
                    let mut stale = l.gen_edit(k, Some(value + 1));
                    if rounds.is_multiple_of(16) {
                        tokio::task::yield_now().await
                    }
                    let result = l.center.commit(&mut x).unwrap();
                    assert_eq!(result.changed, 3);
                    assert_eq!(l.center.commit(&mut same).unwrap().changed, 0);
                    assert!(matches!(
                        l.center.commit(&mut stale),
                        Err(ConfigError::Conflict(_))
                    ));
                    let mut invalid = l.center.begin();
                    invalid.edit(&l.c, k, Some(u64::MAX)).unwrap();
                    assert_eq!(
                        l.center.commit(&mut invalid),
                        Err(ConfigError::Invalid("reserved"))
                    );
                    assert_eq!(l.read(k).unwrap().1, Some(value));
                    assert_eq!(f.read(k), Ok((0, Some(1))));
                    rounds += 1;
                }
                rounds
            }));
        }
        for offset in 0..2 {
            let l = l.clone();
            readers.push(rt.spawn(async move {
                let mut count = 0u64;
                let mut prev = 0;
                while Instant::now() < until {
                    let key = (count + offset) % n + 1;
                    let (v, g) = l.read(key).unwrap();
                    assert!(v >= prev && g.unwrap() <= v + 1);
                    prev = v;
                    assert!(l.a.with_entry(&key, |x| x.is_some()).unwrap());
                    count += 1;
                    if count.is_multiple_of(32) {
                        tokio::task::yield_now().await
                    }
                }
                count
            }));
        }
        rt.block_on(async {
            while writers.iter().chain(&readers).any(|job| !job.is_finished()) {
                if start.elapsed().as_millis() / 15000 > tick {
                    sample(&rt, start);
                    tick += 1
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            for job in writers {
                let count = job.await.unwrap();
                assert!(count > 0);
                success += count;
            }
            for job in readers {
                let count = job.await.unwrap();
                assert!(count > 0);
                checks += count;
            }
        });
        let mut sum = 0;
        for k in 1..=32 {
            let (version, v) = l.read(k).unwrap();
            assert_eq!(version, success);
            sum += v.unwrap() - 1;
            assert_eq!(other.read(k), Ok((0, Some(1))));
        }
        assert_eq!(sum, success);
        println!(
            "mode={mode} editors={n} candidates={} attempts={} changed_tx={success} keys={} conflicts={success} idempotent={success} rejected={success} version={sum} reader_checks={checks}",
            success * 4,
            success * 4,
            success * 3
        );
        sample(&rt, start);
    }
    assert_eq!(rt.metrics().num_alive_tasks(), 0);
}
