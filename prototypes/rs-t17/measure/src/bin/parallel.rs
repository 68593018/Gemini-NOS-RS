//! Linux CPU accounting during actual table access. No affinity or extra pool.
use lab_platform::{
    core::TableSpec,
    data::{Reader, Tables},
};
use std::{collections::HashMap, fs, sync::Arc, time::Instant};
struct State;
impl TableSpec for State {
    type Key = u32;
    type Entry = u64;
    const NAME: &'static str = "state";
}
fn cpu() -> u64 {
    std::thread::yield_now();
    fs::read_to_string("/proc/thread-self/schedstat")
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}
#[inline(never)]
fn query(reader: &Reader<State>) -> u64 {
    (0..100_000u32)
        .map(|k| reader.get(&k).unwrap().unwrap())
        .sum()
}
fn main() -> lab_platform::Result<()> {
    lab_platform::run(async {
        let mut d = Tables::default();
        let mut w = d.create_with::<State, _>(HashMap::new()).unwrap();
        for k in 0..100_000u32 {
            w.upsert(k, u64::from(k)).unwrap();
        }
        let req = d.require::<State>();
        let r = d.prepare().unwrap().reader(&req).unwrap();
        // An async barrier can enqueue both CPU loops on the same worker.
        // Rendezvous on the workers themselves, with a bounded wait.
        use std::sync::atomic::{AtomicUsize, Ordering};
        let gate = Arc::new(AtomicUsize::new(0));
        let start = Instant::now();
        let mut tasks = vec![];
        for _ in 0..2 {
            let reader = r.clone();
            let g = gate.clone();
            tasks.push(tokio::spawn(async move {
                g.fetch_add(1, Ordering::SeqCst);
                while g.load(Ordering::SeqCst) < 2 {
                    assert!(start.elapsed().as_secs() < 5, "second worker unavailable");
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                let tid = fs::read_link("/proc/thread-self").unwrap();
                let start = cpu();
                let t = Instant::now();
                let mut count = 0;
                while t.elapsed().as_secs() < 3 {
                    assert_eq!(query(&reader), 4_999_950_000);
                    count += 1;
                }
                (tid, cpu() - start, count)
            }));
        }

        let mut total = 0;
        for task in tasks {
            let (tid, ns, count) = task.await.unwrap();
            println!("worker={tid:?} cpu_ns={ns} queries={}", count * 100_000u64);
            total += ns;
        }
        let wall = start.elapsed().as_nanos();
        println!(
            "wall_ns={wall} cpu_ns={total} cores={}",
            total as f64 / wall as f64
        );
        if u128::from(total) * 100 <= wall * 105 {
            return Err("NOT VERIFIED: insufficient overlapping CPU time".into());
        }
        Ok(())
    })
}
