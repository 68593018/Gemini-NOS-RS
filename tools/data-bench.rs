//! One Linux release sample per process. See scripts/data-bench.sh.
use nos_platform::data::*;
use std::collections::HashMap;
use std::hint::black_box;
use std::num::NonZeroUsize;
use std::sync::Barrier;
use std::thread;
use std::time::Instant;
use tokio::sync::oneshot;

struct Rows;
impl TableSpec for Rows {
    type Key = usize;
    type Entry = usize;
    const NAME: &'static str = "bench";
}

fn reads(n: usize, get: impl Fn(usize) -> usize) -> (u128, Vec<u128>) {
    let mut samples = Vec::with_capacity(n.div_ceil(16));
    let start = Instant::now();
    for k in 0..n {
        if k % 16 == 0 {
            let t = Instant::now();
            black_box(get(k));
            samples.push(t.elapsed().as_nanos());
        } else {
            black_box(get(k));
        }
    }
    (start.elapsed().as_nanos(), samples)
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mode = args[1].as_str();
    let n: usize = args[2].parse().unwrap();
    let size: usize = args[3].parse().unwrap();
    let subs: usize = args[4].parse().unwrap();
    let readers: usize = args[5].parse().unwrap();
    let mut map = HashMap::with_capacity(n);
    map.extend((0..n).map(|k| (k, 0)));
    let (write_ns, read_ns, mut samples, modified);
    let mut resumed = 0;
    let mut consumed = 0;
    let mut counts = [0; 5];
    if mode == "hash" {
        let start = Instant::now();
        for k in 0..n {
            black_box(map.insert(k, 1));
        }
        write_ns = start.elapsed().as_nanos();
        (read_ns, samples) = reads(n, |k| map[&k]);
        modified = map.values().filter(|v| **v == 1).count();
    } else if mode == "typed" {
        let mut table = Table::<Rows>::with_storage(map);
        let start = Instant::now();
        for k in 0..n {
            black_box(table.upsert(k, 1));
        }
        write_ns = start.elapsed().as_nanos();
        (read_ns, samples) = reads(n, |k| *table.get(&k).unwrap());
        modified = table.iter().filter(|(_, v)| **v == 1).count();
    } else {
        let (mut w, r) = share_table(Table::<Rows>::with_storage(map));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut tasks = Vec::new();
        for _ in 0..subs {
            let mut sub = r.subscribe(NonZeroUsize::new(n).unwrap()).unwrap();
            sub.resync(|_, _| {}).unwrap();
            let (tx, rx) = oneshot::channel();
            tasks.push(runtime.spawn(async move {
                let mut next = std::pin::pin!(sub.next());
                let mut first = Some(tx);
                let mut wakes = 0;
                let update = std::future::poll_fn(|cx| {
                    let result = next.as_mut().poll(cx);
                    if let Some(tx) = first.take() {
                        assert!(result.is_pending());
                        tx.send(()).unwrap();
                    } else {
                        wakes += 1;
                    }
                    result
                })
                .await
                .unwrap();
                let SubscriptionUpdate::Changes { keys, version } = update else {
                    panic!()
                };
                assert_eq!((keys.len(), version), (n, n as u64));
                wakes
            }));
            runtime.block_on(rx).unwrap();
        }
        metrics::take();
        let gate = Barrier::new(readers + 1);
        let mut read_start = Instant::now();
        let get = |k| r.with_entry(&k, |v| *v.unwrap()).unwrap();
        let (elapsed, parallel) = thread::scope(|scope| {
            let threads: Vec<_> = (0..readers)
                .map(|_| {
                    scope.spawn(|| {
                        gate.wait();
                        gate.wait();
                        let (_, samples) = reads(n, get);
                        (Instant::now(), samples)
                    })
                })
                .collect();
            gate.wait();
            read_start = Instant::now();
            gate.wait();
            let start = Instant::now();
            if mode == "single" {
                for k in 0..n {
                    black_box(w.upsert(k, 1).unwrap());
                }
            } else {
                for base in (0..n).step_by(size) {
                    let ops = (base..n.min(base + size))
                        .map(|k| Mutation::Upsert(k, 1))
                        .collect();
                    black_box(w.apply_batch(ops).unwrap());
                }
            }
            let elapsed = start.elapsed().as_nanos();
            (
                elapsed,
                threads
                    .into_iter()
                    .map(|t| t.join().unwrap())
                    .collect::<Vec<_>>(),
            )
        });
        write_ns = elapsed;
        counts = metrics::take();
        modified = r.version().unwrap() as usize;
        for task in tasks {
            resumed += runtime.block_on(task).unwrap();
            consumed += 1;
        }
        if readers == 0 {
            (read_ns, samples) = reads(n, get);
        } else {
            read_ns = parallel
                .iter()
                .map(|x| x.0.duration_since(read_start).as_nanos())
                .max()
                .unwrap();
            samples = parallel.into_iter().flat_map(|x| x.1).collect();
        }
    }
    assert_eq!(modified, n);
    samples.sort_unstable();
    let p = |q: usize| samples[(samples.len() * q).div_ceil(100) - 1];
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let rss = status
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap();
    let [_, locks, snapshots, records, notify] = counts;
    println!(
        "{write_ns},{read_ns},{},{},{},{rss},{modified},{locks},{snapshots},{records},{notify},{resumed},{consumed}",
        p(50),
        p(95),
        p(99)
    );
}
