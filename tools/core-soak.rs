//! P8. One writer with bounded churn and two independent progress witnesses.
use nos_platform::config::tables::ConfigTables;
use nos_platform::data::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
};
use std::time::{Duration, Instant};
use std::{num::NonZeroUsize, thread};

struct Rows;
impl TableSpec for Rows {
    type Key = usize;
    type Entry = u64;
    const NAME: &'static str = "soak";
}
struct Revision;
impl TableSpec for Revision {
    type Key = u8;
    type Entry = Arc<u64>;
    const NAME: &'static str = "revision";
}
fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let [n, batch, seconds] = args[..] else {
        panic!()
    };
    assert!(batch > 1 && batch <= n && seconds > 0);
    let duration = Duration::from_secs(seconds as u64);
    let (mut w, r) = share_table(Table::<Rows>::new());
    let mut b = ConfigTables::default();
    let token = b
        .register::<Revision, _>(
            std::collections::BTreeMap::from([(0, Arc::new(0))]),
            |_, _| Ok(()),
        )
        .unwrap();
    let config = b.freeze().unwrap();
    let revision = config.table(&token).unwrap();
    let mut fast = r.subscribe(NonZeroUsize::new(n).unwrap()).unwrap();
    fast.resync(|_, _| {}).unwrap();
    let progress = Arc::new(AtomicU64::new(0));
    let ack = progress.clone();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .build()
        .unwrap();
    let consumer = runtime.spawn(async move {
        let mut count = 0;
        loop {
            match fast.next().await.unwrap() {
                SubscriptionUpdate::Changes { keys, version } => {
                    assert!(!keys.is_empty() && keys.len() <= n && version > ack.load(Relaxed));
                    ack.store(version, Relaxed);
                    count += 1;
                }
                SubscriptionUpdate::Closed => return count,
                _ => panic!("fast overflow"),
            }
        }
    });
    let done = Arc::new(AtomicBool::new(false));
    let stop = done.clone();
    let reads = Arc::new(AtomicU64::new(0));
    let read_count = reads.clone();
    let reader = r.clone();
    let observer = thread::spawn(move || {
        let mut k = 0;
        while !stop.load(Relaxed) {
            let mut v = 0;
            let ver = reader
                .with_entries(&[k], |_, entry| v = entry.copied().unwrap_or(0))
                .unwrap();
            assert_eq!(v, expected(k, ver, n));
            k = (k + 1) % n;
            read_count.fetch_add(1, Relaxed);
        }
    });
    println!(
        "elapsed_ms,writes,reads,fast_version,lag,commits,churn,overflows,recoveries,rss_kib,max_cycle_us,drained_batches"
    );
    let start = Instant::now();
    let mut last = start;
    let mut total = 0;
    let mut rounds = 0;
    let mut max_cycle = 0;
    let mut previous = (0, 0);
    while start.elapsed() < duration {
        let cycle = Instant::now();
        let mut slow = r.subscribe(NonZeroUsize::MIN).unwrap();
        assert_eq!(slow.resync(|_, _| {}).unwrap(), total);
        metrics::take();
        for _ in 0..n.div_ceil(batch) {
            let ops = (total + 1..=total + batch as u64)
                .map(|v| Mutation::Upsert((v - 1) as usize % n, v))
                .collect();
            w.apply_batch(ops).unwrap();
            total += batch as u64;
        }
        assert!(matches!(
            runtime.block_on(slow.next()),
            Ok(SubscriptionUpdate::ResyncRequired)
        ));
        let mut seen = 0;
        assert_eq!(
            slow.resync(|k, v| {
                assert_eq!(*v, expected(*k, total, n));
                seen += 1;
            })
            .unwrap(),
            total
        );
        assert_eq!(seen, n);
        drop(slow);
        metrics::take();
        total += 1;
        w.upsert((total - 1) as usize % n, total).unwrap();
        assert_eq!(metrics::take()[3], 1);
        let old = revision
            .with_entry(&0, |v| Arc::downgrade(v.unwrap()))
            .unwrap();
        let mut tx = config.begin();
        tx.edit(&revision, 0, Some(Arc::new(total))).unwrap();
        rounds += 1;
        let s = config.commit(&mut tx).unwrap();
        assert_eq!(
            (
                s.version,
                revision.with_entry(&0, |v| **v.unwrap()).unwrap()
            ),
            (rounds, total)
        );
        assert!(old.upgrade().is_none());
        max_cycle = max_cycle.max(cycle.elapsed().as_micros());
        if last.elapsed() >= Duration::from_secs(10) {
            let p = progress.load(Relaxed);
            let q = reads.load(Relaxed);
            assert!(p > previous.0 && q > previous.1);
            previous = (p, q);
            println!(
                "{},{total},{q},{p},{},{rounds},{rounds},{rounds},{rounds},{},{max_cycle},0",
                start.elapsed().as_millis(),
                total - p,
                rss()
            );
            last = Instant::now();
            max_cycle = 0;
        }
    }
    drop(w);
    let count = runtime.block_on(consumer).unwrap();
    done.store(true, Relaxed);
    observer.join().unwrap();
    assert_eq!(progress.load(Relaxed), total);
    assert!(reads.load(Relaxed) > 0);
    assert_eq!(
        r.with_all(|k, v| assert_eq!(*v, expected(*k, total, n)))
            .unwrap(),
        total
    );
    println!(
        "{},{total},{},{total},0,{rounds},{rounds},{rounds},{rounds},{},{max_cycle},{count}",
        start.elapsed().as_millis(),
        reads.load(Relaxed),
        rss()
    );
}

fn expected(k: usize, version: u64, n: usize) -> u64 {
    let first = k as u64 + 1;
    if first > version {
        0
    } else {
        version - (version - first) % n as u64
    }
}
fn rss() -> usize {
    std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|s| s.starts_with("VmRSS:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}
