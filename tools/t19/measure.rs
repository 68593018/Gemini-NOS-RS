//! Shared release harness. Each process measures one selection.
use nos_platform::data::*;
use serde_json::json;
use std::{hint::black_box, sync::Barrier, thread, time::Instant};

pub struct Rows<V>(std::marker::PhantomData<V>);
impl<V> TableSpec for Rows<V> {
    type Key = u64;
    type Entry = V;
    const NAME: &'static str = "measure";
}

pub trait Value: Send + Sync + Clone + 'static {
    fn make(key: u64) -> Self;
    fn field(&self) -> u64;
}
impl Value for u64 {
    fn make(key: u64) -> Self {
        key
    }
    fn field(&self) -> u64 {
        *self
    }
}
impl Value for String {
    fn make(key: u64) -> Self {
        "a".repeat(24 + (key % 48) as usize)
    }
    fn field(&self) -> u64 {
        self.len() as u64
    }
}

pub fn arguments() -> Vec<String> {
    std::env::args().skip(1).collect()
}

pub fn memory() -> (usize, usize) {
    let text = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    let get = |key: &str| {
        text.lines()
            .find(|line| line.starts_with(key))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    };
    (get("Rss:"), get("Pss:"))
}

pub fn emit(op: &str, count: usize, elapsed: u128, mut timings: Vec<u64>) {
    timings.sort_unstable();
    let q = |n: usize| timings[(timings.len() * n).div_ceil(1000) - 1];
    let (rss, pss) = memory();
    println!(
        "{}",
        json!({"op":op,"count":count,"ns":elapsed,"ns_each":elapsed as f64/count as f64,
        "ops_s":count as f64*1e9/elapsed as f64,"p50":q(500),"p95":q(950),"p99":q(990),
        "p999":q(999),"samples":timings.len(),"rss_kib":rss,"pss_kib":pss})
    );
}

pub fn read_load<V: Value>(
    args: &[String],
    mut writer: WriteHandle<Rows<V>>,
    read: impl Fn(&u64) -> u64 + Sync,
) {
    let n: u64 = args[2].parse().unwrap();
    let threads: usize = args[3].parse().unwrap();
    let batch: usize = args[4].parse().unwrap();
    for key in 0..n {
        writer.upsert(key, V::make(key)).unwrap();
    }
    let iterations = if threads == 1 { 1_000_000 } else { 100_000 };
    let gate = Barrier::new(threads + 1);
    thread::scope(|scope| {
        let mut workers = Vec::new();
        for id in 0..threads {
            let (gate, read) = (&gate, &read);
            workers.push(scope.spawn(move || {
                let mut rng = 712367 + id as u64;
                let mut samples = Vec::with_capacity(iterations / 64 + 1);
                for k in 0..2048 {
                    black_box(read(&(k % n)));
                }
                gate.wait();
                let start = Instant::now();
                for i in 0..iterations {
                    rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let key = (rng >> 16) % n;
                    if i % 64 == 0 {
                        let t = Instant::now();
                        black_box(read(&key));
                        samples.push(t.elapsed().as_nanos() as u64);
                    } else {
                        black_box(read(&key));
                    }
                }
                (samples, start.elapsed().as_nanos())
            }));
        }
        gate.wait();
        let mut write_times = Vec::new();
        let writes = 32768;
        let start = Instant::now();
        if batch > 0 {
            for i in (0..writes).step_by(batch) {
                let tick = Instant::now();
                if batch == 1 {
                    writer.upsert(i as u64 % n, V::make(i as u64)).unwrap();
                } else {
                    let operations = (i..i + batch)
                        .map(|j| Mutation::Upsert(j as u64 % n, V::make(j as u64)))
                        .collect();
                    black_box(writer.apply_batch(operations).unwrap());
                }
                write_times.push(tick.elapsed().as_nanos() as u64);
            }
        }
        let elapsed = start.elapsed().as_nanos();
        let mut times = Vec::new();
        let mut wall = 0;
        for worker in workers {
            let (values, duration) = worker.join().unwrap();
            wall = wall.max(duration);
            times.extend(values);
        }
        emit("read", iterations * threads, wall, times);
        if batch > 0 {
            emit("write", writes, elapsed, write_times);
        }
    });
}

// Each executable supplies open(), so both use the native next() future.
pub fn notifications(args: &[String]) {
    use std::{
        future::Future,
        num::NonZeroUsize,
        task::{Context, Poll, Waker},
        time::Instant,
    };
    let (mut writer, reader) = super::open::<u64>();
    let count: usize = args[1].parse().unwrap();
    let mode = args[0].as_str();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut subs: Vec<_> = (0..count)
        .map(|_| {
            reader
                .subscribe(NonZeroUsize::new(if mode == "overflow" { 4 } else { 64 }).unwrap())
                .unwrap()
        })
        .collect();
    for s in &mut subs {
        s.resync(|_, _| {}).unwrap();
    }
    if mode == "alloc" {
        let mut cx = Context::from_waker(Waker::noop());
        let mut sub = subs.pop().unwrap();
        allocation_window(|| {
            for k in 0..10000 {
                std::hint::black_box(reader.with_entry(&k, |v| v.copied()).unwrap());
                assert!(matches!(
                    std::pin::pin!(sub.next()).poll(&mut cx),
                    Poll::Pending
                ));
            }
        });
        positive_control();
        drop(writer);
        allocation_window(|| {
            for _ in 0..10000 {
                assert!(matches!(
                    std::pin::pin!(sub.next()).poll(&mut cx),
                    Poll::Ready(Ok(SubscriptionUpdate::Closed))
                ));
            }
        });
    } else if mode == "close" {
        let mut samples = Vec::with_capacity(2000);
        for _ in 0..2000 {
            let (w, r) = super::open::<u64>();
            let mut waiting: Vec<_> = (0..count)
                .map(|_| r.subscribe(NonZeroUsize::MIN).unwrap())
                .collect();
            for s in &mut waiting {
                s.resync(|_, _| {}).unwrap();
            }
            let tick = Instant::now();
            drop(w);
            for s in &mut waiting {
                assert!(matches!(
                    rt.block_on(s.next()).unwrap(),
                    SubscriptionUpdate::Closed
                ));
            }
            samples.push(tick.elapsed().as_nanos() as u64);
        }
        emit(
            mode,
            samples.len(),
            samples.iter().map(|t| *t as u128).sum(),
            samples,
        );
    } else {
        rt.block_on(async {
            let mut samples = Vec::new();
            let mut recover = Vec::new();
            let start = Instant::now();
            let mut version = 0;
            for i in 0..4000 {
                let tick = Instant::now();
                match mode {
                    "single" => {
                        writer.upsert(i, i).unwrap();
                        version += 1;
                    }
                    "hot" => {
                        for _ in 0..16 {
                            writer.upsert(0, i).unwrap();
                        }
                        version += 16;
                    }
                    "batch" | "overflow" => {
                        writer
                            .apply_batch((0..32).map(|k| Mutation::Upsert(k, i)).collect())
                            .unwrap();
                        version += 32;
                    }
                    _ => panic!("unexpected mode"),
                }
                for sub in &mut subs {
                    match sub.next().await.unwrap() {
                        SubscriptionUpdate::Changes { keys, version: v } => {
                            assert_ne!(mode, "overflow");
                            assert_eq!(version, v);
                            assert_eq!(keys.len(), if mode == "batch" { 32 } else { 1 });
                        }
                        SubscriptionUpdate::ResyncRequired => {
                            assert_eq!(mode, "overflow");
                            let t = Instant::now();
                            let mut rows = 0;
                            assert_eq!(sub.resync(|_, _| rows += 1).unwrap(), version);
                            assert_eq!(rows, 32);
                            recover.push(t.elapsed().as_nanos() as u64);
                        }
                        _ => panic!("closed early"),
                    }
                }
                samples.push(tick.elapsed().as_nanos() as u64);
            }
            emit(mode, samples.len(), start.elapsed().as_nanos(), samples);
            if !recover.is_empty() {
                emit(
                    "resync",
                    recover.len(),
                    recover.iter().map(|t| *t as u128).sum(),
                    recover,
                );
            }
        });
    }
}

#[inline(never)]
pub fn allocation_window(f: impl FnOnce()) {
    black_box(1);
    f();
    black_box(2);
}

#[inline(never)]
pub fn positive_control() {
    for _ in 0..100 {
        black_box(vec![42u8; 127]);
    }
}
