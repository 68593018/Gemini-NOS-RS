use super::*;
use std::{hint::black_box, time::Instant};

#[derive(Default)]
struct Samples {
    ns: Vec<u128>,
    wait: u128,
    hold: u128,
    writes: usize,
    undo: usize,
    bytes: usize,
}
impl Samples {
    fn take<T>(&mut self, f: impl FnOnce() -> T) -> T {
        probe::METRICS.take();
        let start = Instant::now();
        let result = black_box(f());
        self.ns.push(start.elapsed().as_nanos());
        let m = probe::METRICS.take();
        self.wait += m.wait;
        self.hold += m.hold;
        self.writes += m.writes;
        self.undo += m.undone;
        self.bytes += m.bytes;
        result
    }
    fn report(mut self, r: usize, n: u64, k: u64, op: &str, wall: Option<u128>) {
        self.ns.sort_unstable();
        let len = self.ns.len();
        let p = |percent: usize| self.ns[(len * percent).div_ceil(100) - 1];
        let rate = len as f64 * 1e9 / wall.unwrap_or_else(|| self.ns.iter().sum()) as f64;
        println!(
            "TX,{r},{n},{k},{op},{len},{},{},{},{},{:.1},{},{},{},{},{}",
            p(50),
            p(95),
            p(99),
            p(100),
            rate,
            self.wait / len as u128,
            self.hold / len as u128,
            self.writes / len,
            self.undo / len,
            self.bytes / len
        );
    }
}
fn run(l: &Lab, n: u64, k: u64, r: usize, op: &str) {
    let c = &l.center;
    let mut samples = Samples::default();
    let reps = (12000 / k).clamp(60, 4000);
    for i in 0..reps {
        let key = |j: u64| ((i * k + j) * 7919 + 17) % n + 1;
        let v = 1_000_000_000 * (r as u64 + 1) + 100_000 * k + i;
        let mut tx = c.begin();
        match op {
            "direct" => {
                samples
                    .take(|| l.a.reader.with_entry(&key(0), |v| v.copied()))
                    .unwrap();
                continue;
            }
            "locked" => {
                samples
                    .take(|| l.a.with_entry(&key(0), |v| v.copied()))
                    .unwrap();
                continue;
            }
            "view" => {
                samples
                    .take(|| {
                        c.with_running(|v| {
                            let key = key(0);
                            black_box(v.with_entry(&l.a, &key, |x| x.copied())?);
                            black_box(v.with_entry(&l.b, &key, |x| x.copied())?);
                            v.with_entry(&l.c, &key, |x| x.copied())
                        })
                    })
                    .unwrap();
                continue;
            }
            "full" => {
                samples
                    .take(|| {
                        let mut a = l.one(key(0), Some(v + 5_000_000));
                        c.commit(&mut a)
                    })
                    .unwrap();
                continue;
            }
            "empty" => {}
            "add" => tx.edit(&l.c, n + i + 1, Some(v)).unwrap(),
            "delete" => tx.edit(&l.c, n + i + 1, None).unwrap(),
            "reference" => tx.edit(&l.b, n + i + 1, Some(v)).unwrap(),
            "model" => {
                tx = l.one(key(0), Some(v + 2_000_000));
                REJECT.set(true);
            }
            "conflict" | "same" => {
                let target = v + if op == "conflict" {
                    3_500_000
                } else {
                    3_000_000
                };
                tx = l.one(key(0), Some(target));
                let desired = target + u64::from(op == "conflict");
                c.commit(&mut l.one(key(0), Some(desired))).unwrap();
            }
            _ => {
                for j in 0..k {
                    let key = key(j);
                    match op {
                        "tree" => tx.edit(&l.b, key, Some(v + 1_000_000)).unwrap(),
                        "multi" => {
                            tx.edit(&l.a, key, Some(v + 4_000_000)).unwrap();
                            tx.edit(&l.b, key, Some(v + 4_000_000)).unwrap();
                            tx.edit(&l.c, key, Some(v + 4_000_000)).unwrap();
                        }
                        "hash" | "undo" => {
                            tx.edit(&l.a, key, Some(v + 6_000_000 + k * 10000)).unwrap()
                        }
                        _ => unreachable!(),
                    }
                }
            }
        }
        if op == "undo" {
            probe::FAIL.set(Some(k as usize))
        }
        let result = samples.take(|| c.commit(&mut tx));
        REJECT.set(false);
        probe::FAIL.set(None);
        match op {
            "conflict" => assert!(matches!(result, Err(ConfigError::Conflict(_)))),
            "reference" | "model" => assert!(matches!(result, Err(ConfigError::Invalid(_)))),
            "undo" => assert_eq!(result, Err(ConfigError::Execution)),
            "empty" | "same" => assert_eq!(result.unwrap().changed, 0),
            "multi" => assert_eq!(result.unwrap().changed, 3 * k as usize),
            _ => assert_eq!(result.unwrap().changed, k as usize),
        }
    }
    samples.report(r, n, k, op, None)
}
fn concurrent(l: &Lab, n: u64, r: usize) {
    let barrier = Barrier::new(4);
    let mut all = Samples::default();
    let start = Instant::now();
    thread::scope(|s| {
        let mut jobs = Vec::new();
        for id in 1..=4 {
            let barrier = &barrier;
            jobs.push(s.spawn(move || {
                probe::TIMING.set(true);
                let mut samples = Samples::default();
                barrier.wait();
                for i in 1..=2000 {
                    let mut tx = l.gen_edit(id, Some(100_000_000 + i));
                    assert_eq!(
                        samples.take(|| l.center.commit(&mut tx)).unwrap().changed,
                        3
                    );
                }
                samples
            }));
        }
        for job in jobs {
            let m = job.join().unwrap();
            all.ns.extend(m.ns);
            all.wait += m.wait;
            all.hold += m.hold;
            all.writes += m.writes;
            all.bytes += m.bytes;
        }
    });
    all.report(r, n, 3, "parallel", Some(start.elapsed().as_nanos()))
}
#[test]
#[ignore = "Release transaction measurements"]
fn measure() {
    probe::TIMING.set(true);
    for n in [1000, 10000, 100000, 1000000] {
        let l = lab(n);
        for r in 0..4 {
            let reads = if r % 2 == 0 {
                ["direct", "locked"]
            } else {
                ["locked", "direct"]
            };
            for op in reads.into_iter().chain([
                "view",
                "full",
                "empty",
                "add",
                "delete",
                "model",
                "reference",
                "same",
                "conflict",
            ]) {
                run(&l, n, 1, r, op);
            }
            for k in [1, 10, 100, 1000] {
                for op in ["undo", "hash", "tree", "multi"] {
                    run(&l, n, k, r, op)
                }
            }
            concurrent(&l, n, r);
        }
    }
}
