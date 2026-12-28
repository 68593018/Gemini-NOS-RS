use super::*;
use nos_platform::data::*;
use std::{
    num::NonZeroUsize,
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use tokio::sync::oneshot;

#[derive(Clone, Copy, Debug)]
struct Stamp {
    seq: usize,
    value: usize,
    start: Instant,
}
struct Rows;
impl TableSpec for Rows {
    type Key = usize;
    type Entry = Stamp;
    const NAME: &'static str = "events";
}

fn key(i: usize, n: usize, mode: &str) -> usize {
    if mode.ends_with("hot") {
        i % n.min(64)
    } else if mode.ends_with("random") {
        let mut z = (i as u64).wrapping_add(0x9e3779b97f4a7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        (z ^ (z >> 31)) as usize % n
    } else {
        i
    }
}

#[derive(Default)]
struct Stats {
    polls: usize,
    resumes: usize,
    task_polls: usize,
    before_final: usize,
    sets: usize,
    keys: usize,
    largest: usize,
    overflows: usize,
    skipped: usize,
    coalesced: usize,
    scanned: usize,
    elapsed: u64,
    applied: Vec<usize>,
    latency: Vec<u64>,
    records: u64,
    notify: u64,
    forwarded: usize,
}

struct Consumer {
    reader: ReadHandle<Rows>,
    sub: Subscription<Rows>,
    // None means the downstream consumer drains until its writer closes.
    goal: Option<usize>,
    pause: bool,
    slow_gate: Option<oneshot::Receiver<()>>,
    output: Option<WriteHandle<Rows>>,
}

impl Consumer {
    async fn consume(
        mut self,
        n: usize,
        ready: oneshot::Sender<()>,
        start: Arc<std::sync::OnceLock<Instant>>,
    ) -> Stats {
        let mut s = Stats {
            applied: vec![0; n],
            ..Stats::default()
        };
        let mut ready = Some(ready);
        let mut last = 0;
        loop {
            let event = {
                let mut fut = std::pin::pin!(self.sub.next());
                let mut pending = false;
                std::future::poll_fn(|cx| {
                    s.polls += 1;
                    s.resumes += usize::from(pending);
                    let poll = fut.as_mut().poll(cx);
                    pending = poll.is_pending();
                    if let Some(tx) = ready.take() {
                        assert!(pending);
                        tx.send(()).unwrap();
                    }
                    poll
                })
                .await
                .unwrap()
            };
            if let Some(gate) = self.slow_gate.take() {
                gate.await.unwrap();
            }
            match event {
                SubscriptionUpdate::Closed => {
                    assert!(self.goal.is_none());
                    break;
                }
                SubscriptionUpdate::ResyncRequired => {
                    s.overflows += 1;
                    let version = self
                        .sub
                        .resync(|k, v| {
                            s.applied[*k] = v.seq;
                            s.scanned += 1;
                        })
                        .unwrap() as usize;
                    s.skipped += version - last;
                    last = version;
                }
                SubscriptionUpdate::Changes { keys, version } => {
                    let keys: Vec<_> = keys.into_iter().collect();
                    s.sets += 1;
                    s.keys += keys.len();
                    s.largest = s.largest.max(keys.len());
                    s.coalesced += (version as usize - last) - keys.len();
                    last = version as usize;
                    let mut values = Vec::with_capacity(keys.len());
                    self.reader
                        .with_entries(&keys, |k, v| values.push((*k, *v.unwrap())))
                        .unwrap();
                    let mut ops = Vec::new();
                    for (k, mut v) in values {
                        if s.applied[k] == v.seq {
                            continue;
                        }
                        assert!(s.applied[k] < v.seq);
                        s.applied[k] = v.seq;
                        if self.output.is_some() {
                            v.value = v.value.wrapping_mul(3) + 1;
                            ops.push(Mutation::Upsert(k, v));
                        }
                        assert_eq!(
                            v.value,
                            if self.goal.is_none() || self.output.is_some() {
                                v.seq * 3 + 1
                            } else {
                                v.seq
                            }
                        );
                        s.latency.push(ns(v.start));
                    }
                    if !ops.is_empty() {
                        s.forwarded += ops.len();
                        metrics::take();
                        self.output.as_mut().unwrap().apply_batch(ops).unwrap();
                        let counts = metrics::take();
                        s.records += counts[3];
                        s.notify += counts[4];
                    }
                }
            }
            if self.goal.is_some_and(|v| last < v) {
                s.before_final += 1;
            }
            if self.goal == Some(last) {
                break;
            }
            if self.pause {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        }
        s.elapsed = ns(*start.get().unwrap());
        s
    }
}

fn subscription(r: &ReadHandle<Rows>, cap: usize) -> Subscription<Rows> {
    let mut sub = r.subscribe(NonZeroUsize::new(cap).unwrap()).unwrap();
    assert_eq!(sub.resync(|_, _| {}).unwrap(), 0);
    sub
}

fn report(op: &str, stats: Vec<Stats>, expected: &[usize], updates: usize, cap: usize) {
    let count = stats.len();
    if count == 0 {
        return;
    }
    let sum = |get: fn(&Stats) -> usize| stats.iter().map(get).sum::<usize>();
    let elapsed = stats.iter().map(|s| s.elapsed).max().unwrap();
    let keys = sum(|s| s.keys);
    let sets = sum(|s| s.sets);
    let skipped = sum(|s| s.skipped);
    let coalesced = sum(|s| s.coalesced);
    assert_eq!(keys + skipped + coalesced, updates * count);
    for s in &stats {
        assert_eq!(s.applied, expected);
    }
    let extra = json!({
        "consumers":count,"capacity":cap,"polls":sum(|s|s.polls),"next_resumes":sum(|s|s.resumes),
        "task_polls":sum(|s|s.task_polls),"resumes":sum(|s|s.task_polls-1),
        "before_final":sum(|s|s.before_final),
        "sets":sets,"keys":keys,"mean_set":keys as f64/sets.max(1) as f64,
        "max_set":stats.iter().map(|s|s.largest).max().unwrap(),
        "coalesced":coalesced,"merge_ratio":coalesced as f64/(updates*count-skipped).max(1) as f64,
        "overflows":sum(|s|s.overflows),"resyncs":sum(|s|s.overflows),"skipped":skipped,"scanned":sum(|s|s.scanned),
        "keys_s":keys as f64*1e9/elapsed as f64,
        "forwarded":sum(|s|s.forwarded),"output_records":sum(|s|s.records as usize),
        "output_notify":sum(|s|s.notify as usize), "net_skip_ratio":1.-sum(|s|s.latency.len()) as f64/(expected.len()*count) as f64
    });
    let latency: Vec<_> = stats.into_iter().flat_map(|s| s.latency).collect();
    emit(op, latency.len(), elapsed, latency, extra);
}

fn write(
    mut w: WriteHandle<Rows>,
    c: Case,
    inputs: Vec<usize>,
    gate: Option<oneshot::Sender<()>>,
    start: Arc<std::sync::OnceLock<Instant>>,
    barrier: Arc<Barrier>,
    done: Arc<AtomicBool>,
) -> (WriteHandle<Rows>, Vec<u64>, u64, Value) {
    let mut gate = gate;
    let mut lat = Vec::with_capacity(c.n.div_ceil(c.batch));
    metrics::take();
    #[cfg(feature = "bench-profile")]
    metrics::profile();
    barrier.wait();
    let begin = Instant::now();
    start.set(begin).unwrap();
    for (b, chunk) in inputs.chunks(c.batch).enumerate() {
        let at = Instant::now();
        let ops = chunk
            .iter()
            .enumerate()
            .map(|(j, &k)| {
                let seq = b * c.batch + j + 1;
                Mutation::Upsert(
                    k,
                    Stamp {
                        seq,
                        value: seq,
                        start: at,
                    },
                )
            })
            .collect();
        w.apply_batch(ops).unwrap();
        lat.push(ns(at));
        if (b + 1) * c.batch >= c.n.min(2048)
            && let Some(tx) = gate.take()
        {
            tx.send(()).unwrap();
        }
    }
    let elapsed = ns(begin);
    done.store(true, Ordering::Release);
    let [_, locks, snapshots, records, notify] = metrics::take();
    assert_eq!(locks as usize, c.n.div_ceil(c.batch));
    assert_eq!(records, locks * c.subs as u64);
    assert_eq!(records, notify);
    let mut extra = json!({"writes":locks,"snapshots":snapshots,"records":records,"notify":notify});
    extra["modified"] = json!(c.n);
    #[cfg(feature = "bench-profile")]
    {
        let profile = metrics::profile();
        extra["wait_ns"] = json!(profile[0]);
        extra["held_ns"] = json!(profile[1]);
        extra["publish_ns"] = json!(profile[3]);
    }
    (w, lat, elapsed, extra)
}

pub fn run(mode: &str, c: Case) {
    let runtime = if mode == "P2-A" {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
    } else {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_time()
            .build()
            .unwrap()
    };
    runtime.block_on(simulate(mode, c));
}

async fn simulate(mode: &str, c: Case) {
    let n = c.n;
    let two = mode.starts_with("P7") && mode != "P7-one";
    let slow = mode == "P2-C" && c.subs > 0;
    let mut initial = std::collections::HashMap::with_capacity(n);
    if mode.starts_with("P2") || matches!(mode, "P5-read" | "P5-sync" | "P5-lock") {
        let empty = Stamp {
            seq: 0,
            value: 0,
            start: Instant::now(),
        };
        initial.extend((0..n).map(|k| (k, empty)));
    }
    let (writer, r) = share_table(Table::<Rows>::with_storage(initial));
    let (out, b) = share_table(Table::<Rows>::new());
    let mut downstream = Some(out);
    let inputs: Vec<_> = (0..n).map(|i| key(i, n, mode)).collect();
    let mut expected = vec![0; n];
    for (i, &k) in inputs.iter().enumerate() {
        expected[k] = i + 1;
    }
    let distinct = expected.iter().filter(|&&v| v > 0).count();
    let start = Arc::new(std::sync::OnceLock::new());
    let mut tasks = Vec::new();
    let (tx, rx) = oneshot::channel();
    let mut gate = Some(rx);
    let cap = (n / 8).clamp(1, 512);
    for i in 0..c.subs + usize::from(two) {
        let sink = i == c.subs;
        let delayed = slow && i == 0;
        let reader = if sink { b.clone() } else { r.clone() };
        let consumer = Consumer {
            sub: subscription(&reader, if delayed { cap } else { n }),
            reader,
            goal: (!sink).then_some(n),
            pause: delayed || (sink && mode == "P7-slow"),
            slow_gate: if delayed { gate.take() } else { None },
            output: if two && !sink {
                downstream.take()
            } else {
                None
            },
        };
        let (ready, wait) = oneshot::channel();
        let work = consumer.consume(n, ready, start.clone());
        tasks.push(tokio::spawn(async move {
            let mut work = std::pin::pin!(work);
            let mut polls = 0;
            let mut stats = std::future::poll_fn(|cx| {
                polls += 1;
                work.as_mut().poll(cx)
            })
            .await;
            stats.task_polls = polls;
            stats
        }));
        wait.await.unwrap();
    }
    let scan = mode == "P5-sync";
    let readers = match mode {
        "P5-read" | "P5-lock" => 4,
        "P5-sync" => 1,
        _ => 0,
    };
    let barrier = Arc::new(Barrier::new(readers + 1));
    let done = Arc::new(AtomicBool::new(false));
    let observation_start = Instant::now();
    let observers: Vec<_> = (0..readers)
        .map(|_| {
            let reader = r.clone();
            let gate = barrier.clone();
            let done = done.clone();
            thread::spawn(move || {
                let mut sub = scan.then(|| subscription(&reader, n));
                let mut samples = Vec::with_capacity(n);
                gate.wait();
                let t = Instant::now();
                let mut items = 0;
                loop {
                    let at = Instant::now();
                    if let Some(s) = &mut sub {
                        s.resync(|_, v| {
                            std::hint::black_box(v);
                            items += 1;
                        })
                        .unwrap();
                    } else {
                        reader
                            .with_entry(&(samples.len() % n), |v| {
                                std::hint::black_box(v);
                            })
                            .unwrap();
                        items += 1;
                    }
                    samples.push(ns(at));
                    if done.load(Ordering::Acquire) && (scan || samples.len() >= n) {
                        break;
                    }
                }
                (samples, items, t, Instant::now())
            })
        })
        .collect();
    let actual = Case {
        subs: c.subs + usize::from(scan),
        ..c
    };
    let job = move || {
        write(
            writer,
            actual,
            inputs,
            slow.then_some(tx),
            start,
            barrier,
            done,
        )
    };
    let (writer, lat, elapsed, extra) = if mode == "P2-A" {
        job()
    } else {
        tokio::task::spawn_blocking(job).await.unwrap()
    };
    let mut results = Vec::new();
    for task in tasks {
        results.push(task.await.unwrap());
    }
    let mut reads = Vec::new();
    let mut earliest = Instant::now();
    let mut latest = observation_start;
    let mut items = 0;
    for observer in observers {
        let (v, count, t, end) = observer.join().unwrap();
        earliest = earliest.min(t);
        latest = latest.max(end);
        items += count;
        reads.extend(v);
    }
    assert_eq!(r.len().unwrap(), distinct);
    assert_eq!(
        r.with_all(|k, v| assert_eq!((v.seq, v.value), (expected[*k], expected[*k])))
            .unwrap(),
        n as u64
    );
    emit("write", n, elapsed, lat, extra);
    if readers != 0 {
        emit(
            if scan { "scan" } else { "read" },
            items,
            latest.duration_since(earliest).as_nanos() as u64,
            reads,
            json!({}),
        );
    }
    if two {
        let sink = results.pop().unwrap();
        let forwarded = results[0].forwarded;
        assert_eq!(b.len().unwrap(), distinct);
        assert_eq!(
            b.with_all(|k, v| assert_eq!((v.seq, v.value), (expected[*k], expected[*k] * 3 + 1)))
                .unwrap(),
            forwarded as u64
        );
        report("sink", vec![sink], &expected, forwarded, n);
    }
    if slow {
        let lagging = results.remove(0);
        assert!(lagging.overflows > 0);
        report("slow", vec![lagging], &expected, n, cap);
    }
    report("consume", results, &expected, n, n);
    drop(writer);
}
