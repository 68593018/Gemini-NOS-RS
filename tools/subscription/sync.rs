//! Bounded bursts of back-to-back full syncs. Prototype only.
use super::*;
use std::sync::Barrier;

const SCANS: usize = 8;

fn work(key: usize, value: u64) {
    let mut x = key as u64 ^ value.rotate_left(17);
    for _ in 0..12 {
        x = x.wrapping_mul(0x9e3779b97f4a7c15).rotate_left(13);
    }
    std::hint::black_box(x);
}

#[derive(Default)]
struct Times {
    sync: u64,
    tail: u64,
    outside: u64,
    wall: u64,
}

fn scan(sub: &mut Subscription<Rows>, gate: &Barrier, mode: &str, n: usize) -> Times {
    let snapshot = mode.ends_with("-copy");
    let mut times = Times::default();
    let mut previous = 0;
    gate.wait();
    let start = Instant::now();
    for _ in 0..SCANS {
        // Allocate outside the read lock. A fresh Vec replaces the prior view.
        let mut view = Vec::with_capacity(if snapshot { n } else { 0 });
        let mut sum = 0;
        let mut count = 0;
        #[cfg(feature = "bench-profile")]
        let mut last = None;
        let at = Instant::now();
        let version = sub
            .resync(|key, value| {
                count += 1;
                if snapshot {
                    view.push((key.clone(), *value));
                } else {
                    sum += *value;
                    if mode.ends_with("-work") {
                        work(key.0, *value);
                    }
                }
                #[cfg(feature = "bench-profile")]
                if count == n {
                    last = Some(Instant::now());
                }
            })
            .unwrap();
        #[cfg(feature = "bench-profile")]
        {
            times.tail += ns(last.unwrap());
        }
        times.sync += ns(at);
        assert_eq!(count, n);
        if snapshot {
            let process = Instant::now();
            for (key, value) in view {
                sum += value;
                work(key.0, value);
            }
            times.outside += ns(process);
        }
        assert!(version >= previous);
        previous = version;
        // Each committed prefix has exactly values 1..=version, then zeros.
        assert_eq!(sum, version * (version + 1) / 2);
    }
    times.wall = ns(start);
    times
}

pub(super) fn run(c: Case, w: &mut WriteHandle<Rows>, r: &ReadHandle<Rows>, mode: &str) -> Value {
    let gate = Barrier::new(c.subs + 1);
    std::thread::scope(|scope| {
        let readers: Vec<_> = (0..c.subs)
            .map(|_| {
                let mut sub = watch(r, c.n);
                let gate = &gate;
                // Keep the slot registered until all writes are measured.
                scope.spawn(move || (scan(&mut sub, gate, mode, c.n), sub))
            })
            .collect();
        gate.wait();
        let mut row = write(w, c, |_| {});
        let mut total = Times::default();
        for reader in readers {
            let (t, _sub) = reader.join().unwrap();
            total.sync += t.sync;
            total.tail += t.tail;
            total.outside += t.outside;
            total.wall = total.wall.max(t.wall);
        }
        let scans = SCANS * c.subs;
        row["resyncs"] = json!(scans);
        row["sync_ns"] = json!(total.sync / scans as u64);
        row["outside_ns"] = json!(total.outside / scans as u64);
        row["scan_keys_s"] = json!(rate(c.n * scans, total.wall));
        #[cfg(feature = "bench-profile")]
        {
            row["ack_tail_ns"] = json!(total.tail / scans as u64);
        }
        row
    })
}
