//! Isolated Data Core comparison, no network access or custom scheduler.
mod fixture;
use fixture::{Number, Numbers};
use nos_platform::data::{Table, share_table};
use std::{sync::Arc, time::Instant};
use tokio::{runtime::Builder, sync::Barrier, task::yield_now};

const N: u32 = 100_000;

fn report(kind: &str, mut samples: Vec<u128>, seconds: f64) {
    samples.sort_unstable();
    let q = |percent: usize| samples[samples.len() * percent / 100 - 1];
    println!(
        "{kind} count={} wall_s={seconds} rate_s={} p50_ns={} p95_ns={} p99_ns={}",
        samples.len(),
        samples.len() as f64 / seconds,
        q(50),
        q(95),
        q(99)
    );
}

#[test]
#[ignore = "release runtime measurement, set NOS_BENCH_MODE"]
fn single_writer_four_readers() {
    let mode = std::env::var("NOS_BENCH_MODE").unwrap();
    let rt = match mode.as_str() {
        "current" => Builder::new_current_thread().build(),
        "auto" => Builder::new_multi_thread()
            .worker_threads(std::thread::available_parallelism().unwrap().get())
            .build(),
        "1" | "2" | "4" => Builder::new_multi_thread()
            .worker_threads(mode.parse().unwrap())
            .build(),
        _ => panic!("invalid mode"),
    }
    .unwrap();
    println!("mode={mode} schedulers={}", rt.metrics().num_workers());
    rt.block_on(async {
        let mut table = Table::<Numbers>::new();
        for key in 0..N {
            table.upsert(key, Number(key));
        }
        let (mut writer, reader) = share_table(table);
        let gate = Arc::new(Barrier::new(5));
        let readers: Vec<_> = (0..4)
            .map(|_| {
                let r = reader.clone();
                let start = gate.clone();
                tokio::spawn(async move {
                    let mut samples = Vec::with_capacity(N as usize);
                    start.wait().await;
                    for key in 0..N {
                        let t = Instant::now();
                        let v = r.with_entry(&key, |x| x.unwrap().0).unwrap();
                        samples.push(t.elapsed().as_nanos());
                        assert!(v == key || v == key + N);
                        if key % 64 == 63 {
                            yield_now().await;
                        }
                    }
                    samples
                })
            })
            .collect();
        let t = Instant::now();
        let writes = tokio::spawn(async move {
            let mut samples = Vec::with_capacity(N as usize);
            gate.wait().await;
            for key in 0..N {
                let at = Instant::now();
                let old = writer.upsert(key, Number(key + N)).unwrap();
                samples.push(at.elapsed().as_nanos());
                assert_eq!(old.unwrap().0, key);
                if key % 64 == 63 {
                    yield_now().await;
                }
            }
            samples
        });
        let writes = writes.await.unwrap();
        let mut reads = Vec::with_capacity(4 * N as usize);
        for task in readers {
            reads.extend(task.await.unwrap());
        }
        let seconds = t.elapsed().as_secs_f64();
        assert_eq!(reader.version().unwrap(), u64::from(N));
        report("write", writes, seconds);
        report("read", reads, seconds);
    });
}
