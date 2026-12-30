use super::*;
use nos_platform::config::tables::*;
use serde::{Deserialize, Serialize};
use std::{
    hint::black_box,
    sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

static CLONES: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct ValueRow(u64);
impl Clone for ValueRow {
    fn clone(&self) -> Self {
        CLONES.fetch_add(1, Ordering::Relaxed);
        Self(self.0)
    }
}
struct Plan;
impl nos_platform::data::TableSpec for Plan {
    type Key = usize;
    type Entry = ValueRow;
    const NAME: &'static str = "plan";
}
fn version(c: &ConfigCenter) -> u64 {
    c.with_running(|v| Ok(v.version())).unwrap()
}
fn build(n: usize) -> (ConfigTables, Registration<Plan>) {
    let mut b = ConfigTables::default();
    b.history_limits(HistoryLimits {
        records: 5000,
        keys: 5000,
    });
    let token = b
        .register_persistent::<Plan, _>(
            (0..n)
                .map(|i| (i, ValueRow(i as u64)))
                .collect::<std::collections::BTreeMap<_, _>>(),
            |k, v| {
                if *k != 0 && v.is_some_and(|r| r.0 != *k as u64) {
                    Err("index")
                } else {
                    Ok(())
                }
            },
        )
        .unwrap();
    (b, token)
}
struct Phase {
    op: &'static str,
    rss: u64,
    cpu: u64,
    elapsed: u64,
    samples: Vec<u64>,
}
impl Phase {
    fn measure<T>(op: &'static str, count: usize, mut work: impl FnMut() -> T) -> Self {
        let rss = rss();
        CLONES.store(0, Ordering::Relaxed);
        let mut samples = Vec::with_capacity(count);
        let cpu_start = cpu();
        let start = Instant::now();
        for _ in 0..count {
            let t = Instant::now();
            let result = work();
            samples.push(ns(t));
            black_box(result);
        }
        let elapsed = ns(start);
        Self {
            op,
            rss,
            cpu: cpu() - cpu_start,
            elapsed,
            samples,
        }
    }
    fn report(self, mut extra: Value) {
        let clones = CLONES.load(Ordering::Relaxed);
        if matches!(self.op, "snapshot" | "publish" | "commit" | "receive") {
            assert_eq!(clones, 0);
        }
        extra["model_clones"] = json!(clones);
        extra["thread_cpu_ns"] = json!(self.cpu);
        extra["rss_before"] = json!(self.rss);
        emit(
            self.op,
            self.samples.len(),
            self.elapsed,
            self.samples,
            extra,
        );
    }
}

pub fn run(_: &str, c: Case) {
    let n = c.n;
    let mut probe = 0;
    let start = Instant::now();
    for _ in 0..20000 {
        let before = cpu();
        black_box(Instant::now().elapsed());
        probe += cpu() - before;
    }
    emit(
        "cpu_probe",
        20000,
        ns(start),
        vec![],
        json!({"thread_cpu_ns":probe}),
    );
    let (b, token) = build(n);
    let config = b.freeze().unwrap();
    let table = config.table(&token).unwrap();
    let fields = || json!({"rows":n,"payload_bytes":size_of::<u64>()*n});
    let mut generation = 0;
    Phase::measure("retain", 16, || {
        generation += 1;
        let mut tx = config.begin();
        tx.edit(&table, 0, Some(ValueRow(generation))).unwrap();
        config.commit(&mut tx).unwrap()
    })
    .report(fields());
    let old = version(&config);
    Phase::measure("snapshot", 50000, || version(&config)).report(fields());

    CLONES.store(0, Ordering::Relaxed);
    let gate = Barrier::new(5);
    let (latencies, work, elapsed) = thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let mut samples = Vec::with_capacity(25000);
                    gate.wait();
                    gate.wait();
                    let start = cpu();
                    for _ in 0..25000 {
                        let at = Instant::now();
                        let s = version(&config);
                        samples.push(ns(at));
                        assert_eq!(s, old);
                    }
                    (samples, cpu() - start, Instant::now())
                })
            })
            .collect();
        gate.wait();
        let start = Instant::now();
        gate.wait();
        let mut times = Vec::new();
        let mut cost = 0;
        let mut end = start;
        for job in threads {
            let (s, c, e) = job.join().unwrap();
            times.extend(s);
            cost += c;
            end = end.max(e);
        }
        (times, cost, end.duration_since(start).as_nanos() as u64)
    });
    assert_eq!(CLONES.load(Ordering::Relaxed), 0);
    emit(
        "parallel",
        latencies.len(),
        elapsed,
        latencies,
        json!({"thread_cpu_ns":work,"model_clones":0,"readers":4}),
    );
    let loops = (2_000_000 / n).clamp(20, 2000);
    Phase::measure("begin", loops, || config.begin()).report(fields());
    Phase::measure("validate", loops, || {
        config.begin().edit(&table, 0, Some(ValueRow(1))).unwrap()
    })
    .report(fields());
    publication(&config, &table, loops, "commit", 0);
    publication(&config, &table, loops, "publish", c.subs);
    Phase::measure("rollback", loops, || {
        config.rollback_previous(None).unwrap()
    })
    .report(fields());
    assert_eq!(version(&config), old + 3 * loops as u64);
    let expected = table.with_entry(&0, |v| v.unwrap().0).unwrap();
    let dir = env::current_dir()
        .unwrap()
        .join(format!("save-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("startup");
    let save = Phase::measure("save", 5, || config.save(&path).unwrap());
    let mut file = fields();
    file["file_bytes"] = json!(fs::metadata(&path).unwrap().len());
    save.report(file.clone());
    let load = || {
        let (b, r) = build(0);
        let c = b.startup(&path, |_| Ok(())).unwrap();
        (c, r)
    };
    Phase::measure("load", 5, load).report(file);
    let (restored, r) = load();
    assert_eq!(version(&restored), version(&config));
    assert_eq!(
        restored.table(&r).unwrap().with_entry(&0, |v| v.unwrap().0),
        Ok(expected)
    );
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

// Separate construction from commit and from delivery. One synchronous drain per revision.
fn publication(
    config: &ConfigCenter,
    table: &ConfigTable<Plan>,
    count: usize,
    op: &str,
    subs: usize,
) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut receivers: Vec<_> = (0..subs)
        .map(|_| {
            let mut s = table.subscribe(1.try_into().unwrap()).unwrap();
            s.resync(|_, _| Ok(())).unwrap();
            s
        })
        .collect();
    let mut timings = Vec::new();
    let mut delivered = Vec::new();
    let mut commit_cpu = 0;
    let mut receive_cpu = 0;
    let base = version(config);
    for _ in 0..count {
        let mut tx = config.begin();
        tx.edit(table, 0, Some(ValueRow(version(config) + 1)))
            .unwrap();
        CLONES.store(0, Ordering::Relaxed);
        let before = cpu();
        let t = Instant::now();
        let revision = config.commit(&mut tx).unwrap();
        timings.push(ns(t));
        commit_cpu += cpu() - before;
        if subs > 0 {
            let before = cpu();
            let t = Instant::now();
            rt.block_on(async {
                for r in &mut receivers {
                    assert!(matches!(r.next().await.unwrap(),nos_platform::data::SubscriptionUpdate::Changes{version,..} if version==revision.version));
                }
            });
            delivered.push(ns(t));
            receive_cpu += cpu() - before;
        }
        assert!(CLONES.load(Ordering::Relaxed) <= 2);
    }
    assert_eq!(base + count as u64, version(config));
    emit(
        op,
        count,
        timings.iter().sum(),
        timings,
        json!({"thread_cpu_ns":commit_cpu,"receivers":subs}),
    );
    if subs > 0 {
        emit(
            "receive",
            count,
            delivered.iter().sum(),
            delivered,
            json!({"thread_cpu_ns":receive_cpu,"receivers":subs}),
        );
    }
}
