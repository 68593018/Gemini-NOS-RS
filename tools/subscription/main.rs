//! RS-T6.2. No bench feature is enabled for the throughput binary.
mod sync;
use nos_platform::data::*;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    num::NonZeroUsize,
    time::{Duration, Instant},
};

#[derive(Debug, Eq, PartialEq)]
struct Key(usize);
#[cfg(feature = "bench-profile")]
thread_local! {
    static HASH: std::cell::Cell<u64>=const {std::cell::Cell::new(0)};
    static CLONE: std::cell::Cell<u64>=const {std::cell::Cell::new(0)};
}
impl Clone for Key {
    fn clone(&self) -> Self {
        #[cfg(feature = "bench-profile")]
        CLONE.set(CLONE.get() + 1);
        Self(self.0)
    }
}
impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        #[cfg(feature = "bench-profile")]
        HASH.set(HASH.get() + 1);
        self.0.hash(h);
    }
}
struct Rows;
impl TableSpec for Rows {
    type Key = Key;
    type Entry = u64;
    const NAME: &'static str = "subscription";
}
#[derive(Clone, Copy)]
struct Case {
    n: usize,
    batch: usize,
    subs: usize,
    hot: bool,
}
fn ns(t: Instant) -> u64 {
    t.elapsed().as_nanos() as u64
}
fn rate(n: usize, t: u64) -> f64 {
    n as f64 * 1e9 / t.max(1) as f64
}
fn key(i: usize, c: Case) -> Key {
    Key(if c.hot { i % 16 } else { i })
}

fn write(w: &mut WriteHandle<Rows>, c: Case, mut progress: impl FnMut(usize)) -> Value {
    let mut lat = Vec::with_capacity(c.n.div_ceil(c.batch));
    #[cfg(feature = "bench-profile")]
    {
        HASH.take();
        CLONE.take();
        metrics::take();
        metrics::profile();
    }
    let start = Instant::now();
    for base in (0..c.n).step_by(c.batch) {
        let at = Instant::now();
        let end = c.n.min(base + c.batch);
        let ops = (base..end)
            .map(|i| Mutation::Upsert(key(i, c), i as u64 + 1))
            .collect();
        std::hint::black_box(w.apply_batch(ops).unwrap());
        lat.push(ns(at));
        progress(end);
    }
    let elapsed = ns(start);
    lat.sort_unstable();
    let mut row = json!({"write_ns":elapsed,"writes_s":rate(c.n,elapsed),"samples":lat.len()});
    for (name, q) in [
        ("p50", 500),
        ("p95", 950),
        ("p99", 990),
        ("p999", 999),
        ("max", 1000),
    ] {
        row[name] = json!(lat[(lat.len() * q).div_ceil(1000) - 1]);
    }
    #[cfg(feature = "bench-profile")]
    {
        let [_, locks, snapshots, records, notify] = metrics::take();
        assert_eq!(locks as usize, lat.len());
        assert_eq!(locks, snapshots);
        assert_eq!(records, locks * c.subs as u64);
        assert_eq!(notify, records);
        row["hash"] = json!(HASH.take());
        row["clone"] = json!(CLONE.take());
        row["records"] = json!(records);
        row["notify"] = json!(notify);
        for (name, value) in [
            "wait_ns",
            "held_ns",
            "registry_ns",
            "publish_ns",
            "notify_ns",
            "inserted",
            "growths",
            "growth_ns",
            "temp_growths",
        ]
        .into_iter()
        .zip(metrics::profile())
        {
            row[name] = json!(value);
        }
    }
    row
}

fn watch(r: &ReadHandle<Rows>, capacity: usize) -> Subscription<Rows> {
    let mut s = r.subscribe(NonZeroUsize::new(capacity).unwrap()).unwrap();
    assert_eq!(s.resync(|_, _| {}).unwrap(), 0);
    s
}

fn verify(r: &ReadHandle<Rows>, c: Case) {
    assert_eq!(r.len().unwrap(), c.n);
    assert_eq!(
        r.with_all(|k, v| {
            let expected = if !c.hot {
                k.0 + 1
            } else if k.0 < 16 {
                k.0 + 1 + (c.n - k.0 - 1) / 16 * 16
            } else {
                0
            };
            assert_eq!(*v, expected as u64);
        })
        .unwrap(),
        c.n as u64
    );
}

fn backlog(c: Case, w: &mut WriteHandle<Rows>, r: &ReadHandle<Rows>) -> Value {
    let mut subs: Vec<_> = (0..c.subs).map(|_| watch(r, c.n)).collect();
    let mut row = write(w, c, |_| {});
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let count = if c.hot { 16 } else { c.n };
    let start = Instant::now();
    rt.block_on(async {
        for sub in &mut subs {
            let SubscriptionUpdate::Changes { keys, version } = sub.next().await.unwrap() else {
                panic!()
            };
            assert_eq!(version, c.n as u64);
            assert_eq!(keys.len(), count);
            assert!(keys.iter().all(|k| k.0 < count));
        }
    });
    row["drain_keys_s"] = json!(rate(count * c.subs, ns(start)));
    row["delivered"] = json!(count * c.subs);
    row["resyncs"] = json!(0);
    row
}

fn live(c: Case, w: &mut WriteHandle<Rows>, r: &ReadHandle<Rows>) -> Value {
    use tokio::sync::oneshot;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_time()
        .build()
        .unwrap();
    rt.block_on(async {
        let (tx, rx) = oneshot::channel();
        let mut gate = Some(rx);
        let mut tasks = Vec::new();
        for i in 0..c.subs {
            let slow = i == 0;
            let start = if slow { gate.take() } else { None };
            let mut sub = watch(r, if slow { 512 } else { c.n });
            let reader = r.clone();
            let (ready, wait) = oneshot::channel();
            tasks.push(tokio::spawn(async move {
                let mut seen = vec![0; c.n];
                let (mut delivered, mut resyncs, mut sets) = (0, 0, 0);
                ready.send(()).unwrap();
                if let Some(gate) = start {
                    gate.await.unwrap();
                }
                loop {
                    let version = match sub.next().await.unwrap() {
                        SubscriptionUpdate::Changes { keys, version } => {
                            delivered += keys.len();
                            sets += 1;
                            let keys: Vec<_> = keys.into_iter().collect();
                            reader
                                .with_entries(&keys, |k, v| seen[k.0] = *v.unwrap())
                                .unwrap();
                            version
                        }
                        SubscriptionUpdate::ResyncRequired => {
                            assert!(slow);
                            resyncs += 1;
                            sub.resync(|k, v| seen[k.0] = *v).unwrap()
                        }
                        _ => panic!(),
                    };
                    if version == c.n as u64 {
                        break;
                    }
                    if slow {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                }
                let end = Instant::now();
                assert!(seen.iter().enumerate().all(|(k, v)| *v == k as u64 + 1));
                if slow {
                    assert!(resyncs > 0);
                } else {
                    assert_eq!(delivered, c.n);
                }
                (delivered, resyncs, sets, end)
            }));
            wait.await.unwrap();
        }
        let start = Instant::now();
        let mut tx = Some(tx);
        let mut row = write(w, c, |end| {
            if end >= 2048
                && let Some(sender) = tx.take()
            {
                sender.send(()).unwrap();
            }
        });
        let mut fast = start;
        let mut sets = 0;
        for (i, t) in tasks.into_iter().enumerate() {
            let (delivered, resyncs, k, end) = t.await.unwrap();
            if i == 0 {
                row["resyncs"] = json!(resyncs);
                row["slow_keys"] = json!(delivered);
            } else {
                fast = fast.max(end);
                sets += k;
            }
        }
        row["fast_sets"] = json!(sets);
        row["fast_keys_s"] = json!(rate(
            c.n * (c.subs - 1),
            fast.duration_since(start).as_nanos() as u64
        ));
        row
    })
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mode = &args[1];
    let c = Case {
        n: args[2].parse().unwrap(),
        batch: args[3].parse().unwrap(),
        subs: args[4].parse().unwrap(),
        hot: matches!(mode.as_str(), "P5" | "P6"),
    };
    assert!(c.n >= 2048 && c.batch > 0);
    let mut initial = HashMap::with_capacity(c.n);
    initial.extend((0..c.n).map(|i| (Key(i), 0)));
    let (mut w, r) = share_table(Table::<Rows>::with_storage(initial));
    let mut row = match mode.as_str() {
        "P1" | "P2" | "P3" | "P4" | "P5" | "P6" => backlog(c, &mut w, &r),
        "P7" | "P8" | "P7-work" | "P8-work" | "P7-copy" | "P8-copy" => {
            sync::run(c, &mut w, &r, mode)
        }
        "P9" => live(c, &mut w, &r),
        _ => panic!(),
    };
    verify(&r, c);
    row["peak_kib"] = json!(
        std::fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .find(|l| l.starts_with("VmHWM:"))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse::<usize>()
            .unwrap()
    );
    println!("{row}");
}
