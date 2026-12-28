use super::*;
use nos_platform::config::{Config, Validate};
use serde::{Deserialize, Serialize};
use std::{
    hint::black_box,
    sync::{
        Arc, Barrier,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

static CLONES: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Plan {
    generation: u64,
    rows: Vec<u64>,
}
impl Clone for Plan {
    fn clone(&self) -> Self {
        CLONES.fetch_add(1, Ordering::Relaxed);
        Self {
            generation: self.generation,
            rows: self.rows.clone(),
        }
    }
}
impl Validate for Plan {
    type Error = &'static str;
    fn validate(&self) -> Result<(), Self::Error> {
        if self.rows.iter().enumerate().all(|(i, &v)| i as u64 == v) {
            Ok(())
        } else {
            Err("index")
        }
    }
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
    let config = Config::new(Plan {
        generation: 1_000_000,
        rows: (0..n as u64).collect(),
    })
    .unwrap();
    let original = config.snapshot();
    let bytes = serde_json::to_vec(original.value()).unwrap().len();
    let fields = || json!({"json_bytes":bytes,"payload_bytes":size_of::<u64>()*n});
    let mut held = Vec::new();
    let weak = Arc::downgrade(&original);
    let phase = Phase::measure("retain", 16, || {
        let mut t = config.begin();
        t.edit().generation += 1;
        held.push(config.snapshot());
        config.commit(t).unwrap()
    });
    let mut data = fields();
    data["extra_live_bytes"] = json!(
        held.iter()
            .map(|s| s.value().rows.capacity() * 8)
            .sum::<usize>()
    );
    phase.report(data);
    drop(original);
    drop(held);
    assert!(weak.upgrade().is_none());
    let old = config.snapshot();
    Phase::measure("snapshot", 50000, || config.snapshot()).report(fields());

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
                        let s = config.snapshot();
                        samples.push(ns(at));
                        assert!(Arc::ptr_eq(&old, &s));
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
        black_box(old.value()).validate().unwrap()
    })
    .report(fields());
    publication(&config, loops, "commit", 0);
    publication(&config, loops, "publish", c.subs);
    Phase::measure("rollback", loops, || config.rollback(&old).unwrap()).report(fields());
    assert_eq!(old.value(), config.snapshot().value());

    let dir = env::current_dir()
        .unwrap()
        .join(format!("save-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("startup");
    let save = Phase::measure("save", 5, || config.save(&path).unwrap());
    let mut file = fields();
    file["file_bytes"] = json!(fs::metadata(&path).unwrap().len());
    assert_eq!(file["file_bytes"], json!(bytes + 16));
    save.report(file.clone());
    Phase::measure("load", 5, || Config::<Plan>::load(&path, None).unwrap()).report(file);
    let recovered = Config::<Plan>::load(&path, None).unwrap().snapshot();
    assert_eq!(recovered.value(), old.value());
    assert_eq!(recovered.version(), config.snapshot().version());
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

// Separate construction from commit and from delivery. One synchronous drain per revision.
fn publication(config: &Config<Plan>, count: usize, op: &str, subs: usize) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut receivers: Vec<_> = (0..subs)
        .map(|_| {
            let mut s = config.subscribe();
            rt.block_on(s.next()).unwrap();
            s
        })
        .collect();
    let mut timings = Vec::new();
    let mut delivered = Vec::new();
    let mut commit_cpu = 0;
    let mut receive_cpu = 0;
    let version = config.snapshot().version();
    for _ in 0..count {
        let mut tx = config.begin();
        tx.edit().generation += 1;
        CLONES.store(0, Ordering::Relaxed);
        let before = cpu();
        let t = Instant::now();
        let revision = config.commit(tx).unwrap();
        timings.push(ns(t));
        commit_cpu += cpu() - before;
        if subs > 0 {
            let before = cpu();
            let t = Instant::now();
            rt.block_on(async {
                for r in &mut receivers {
                    assert!(Arc::ptr_eq(&revision, &r.next().await.unwrap()));
                }
            });
            delivered.push(ns(t));
            receive_cpu += cpu() - before;
        }
        assert_eq!(CLONES.load(Ordering::Relaxed), 0);
    }
    assert_eq!(version + count as u64, config.snapshot().version());
    emit(
        op,
        count,
        timings.iter().sum(),
        timings,
        json!({"thread_cpu_ns":commit_cpu,"model_clones":0,"receivers":subs}),
    );
    if subs > 0 {
        emit(
            "receive",
            count,
            delivered.iter().sum(),
            delivered,
            json!({"thread_cpu_ns":receive_cpu,"model_clones":0,"receivers":subs}),
        );
    }
}
