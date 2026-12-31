// Built as a test example in a detached archive, using T28 entries.
include!("../../../tools/t28/basic.rs");
use nos_platform::data::SubscriptionUpdate::*;
use std::{num::NonZeroUsize, ops::Bound::*, sync::Barrier};
fn sample(name: &str, n: u32, mut f: impl FnMut(u32)) {
    let mut raw = Vec::with_capacity(n as usize);
    for i in 0..n {
        let t = Instant::now();
        f(i);
        raw.push(t.elapsed().as_nanos());
    }
    println!("{name},{raw:?}");
}
fn main() {
    let n: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
    let k = |i: u32| key(i.wrapping_mul(7919) % n);
    let mut h = std::collections::HashMap::new();
    for i in 0..n {
        h.insert(key(i), entry(key(i), 1));
    }
    sample("hash_get", 20000, |i| {
        black_box(h.get(&k(i)).unwrap());
    });
    sample("hash_update", 20000, |i| {
        assert!(h.insert(k(i), entry(k(i), 2)).is_some());
    });
    drop(h);
    let (mut w, r) = nos_route::create_rib();
    for i in 0..n {
        w.insert(key(i), entry(key(i), 1)).unwrap();
    }
    let o = r.ordered();
    sample("exact", 20000, |i| {
        o.with_entry(&k(i), |x| {
            black_box(x.unwrap());
        })
        .unwrap()
    });
    sample("lpm", 20000, |i| {
        r.prefixes()
            .longest_match(&k(i), |x| {
                black_box(x.unwrap());
            })
            .unwrap()
    });
    for (name, p) in [("head", 0), ("mid", n / 2), ("tail", n - 256)] {
        sample(name, 500, |_| {
            assert_eq!(
                o.page(
                    (Included(&key(p)), Unbounded),
                    None,
                    NonZeroUsize::new(256).unwrap(),
                    |_, v| {
                        black_box(v);
                    }
                )
                .unwrap()
                .count,
                256
            );
        });
    }
    sample("insert", 2000, |i| {
        w.insert(key(n + i), entry(key(n + i), 1)).unwrap();
    });
    sample("delete", 2000, |i| {
        assert!(w.remove(&key(n + i)).unwrap().is_some());
    });
    for readers in [0, 1, 4] {
        let gate = Barrier::new(readers + 1);
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            for _ in 0..readers {
                s.spawn(|| {
                    gate.wait();
                    let mut i = 0;
                    while !done.load(std::sync::atomic::Ordering::Relaxed) {
                        o.with_entry(&k(i), |v| {
                            black_box(v.unwrap());
                        })
                        .unwrap();
                        i += 1;
                    }
                    println!("reads {readers} {i}");
                });
            }
            gate.wait();
            sample(&format!("update{readers}"), 20000, |i| {
                w.upsert(k(i), entry(k(i), i + 3)).unwrap();
            });
            done.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }
    sample("batch1000", 20, |i| {
        let ops = (0..1000)
            .map(|j| Mutation::Update(key(j), entry(key(j), i + 1)))
            .collect();
        assert_eq!(w.apply_batch(ops).unwrap().len(), 1000);
    });
    let mut sub = o.subscribe(NonZeroUsize::new(8).unwrap()).unwrap();
    sub.resync(|_, _| {}).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    for times in [1, 16] {
        sample(&format!("notify{times}"), 2000, |i| {
            for j in 0..times {
                w.upsert(k(i), entry(k(i), j + 1)).unwrap();
            }
            assert!(
                matches!(rt.block_on(sub.next()).unwrap(),Changes{keys,..} if keys.len()==1 && keys.contains(&k(i)))
            );
        });
    }
    sample("overflow", 1, |_| {
        for i in 0..9 {
            w.upsert(key(i), entry(key(i), 7)).unwrap();
        }
        assert!(matches!(rt.block_on(sub.next()).unwrap(), ResyncRequired));
    });
    sample("resync", 1, |_| {
        let mut c = 0;
        sub.resync(|_, _| c += 1).unwrap();
        assert_eq!(c, n);
    });
}
