use super::*;
use nos_platform::data::*;
use std::{
    cell::Cell,
    collections::HashMap,
    hash::{Hash, Hasher},
    hint::black_box,
    num::NonZeroUsize,
};

thread_local! {static CLONES:Cell<u64>=const{Cell::new(0)}; static HASHES:Cell<u64>=const{Cell::new(0)};}
#[derive(Eq, PartialEq)]
struct CountKey(usize);
impl Clone for CountKey {
    fn clone(&self) -> Self {
        CLONES.set(CLONES.get() + 1);
        Self(self.0)
    }
}
impl Hash for CountKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        HASHES.set(HASHES.get() + 1);
        self.0.hash(state);
    }
}

#[derive(Hash, Eq, PartialEq, Clone)]
struct Prefix<const N: usize> {
    addr: [u8; N],
    length: u8,
}
#[derive(Debug, PartialEq)]
struct Route<const N: usize> {
    next: [u8; N],
    metric: u32,
    port: u32,
    tag: u64,
}
#[derive(Debug, PartialEq)]
struct Forward {
    port: u32,
    vlan: u16,
    flags: u16,
}
struct Model<K, V>(std::marker::PhantomData<(K, V)>);
impl<K, V> TableSpec for Model<K, V> {
    type Key = K;
    type Entry = V;
    const NAME: &'static str = "model";
}
pub fn run(mode: &str, c: Case) {
    match mode {
        "P4-v4" => measure(
            mode,
            c,
            |i| Prefix {
                addr: (i as u32).to_be_bytes(),
                length: 32,
            },
            |i| Route {
                next: (i as u32).to_be_bytes(),
                metric: 10,
                port: 1,
                tag: i as u64,
            },
        ),
        "P4-v6" => measure(
            mode,
            c,
            |i| Prefix {
                addr: (i as u128).to_be_bytes(),
                length: 128,
            },
            |i| Route {
                next: (i as u128).to_be_bytes(),
                metric: 10,
                port: 1,
                tag: i as u64,
            },
        ),
        "P4-mac" => measure(
            mode,
            c,
            |i| <[u8; 6]>::try_from(&i.to_be_bytes()[2..]).unwrap(),
            |i| Forward {
                port: i as u32,
                vlan: 1,
                flags: 0,
            },
        ),
        "P4-large" => measure(mode, c, |i| i, |i| [i as u64; 128]),
        "P3-profile" | "P3-hot" => measure(mode, c, CountKey, |i| i),
        "P3-temp" => temporaries(c),
        _ => measure(mode, c, |i| i, |i| i),
    }
}

fn measure<K: Eq + Hash + Clone, V: std::fmt::Debug + PartialEq>(
    mode: &str,
    c: Case,
    key: impl Fn(usize) -> K,
    val: impl Fn(usize) -> V,
) {
    let n = c.n;
    let mut map = HashMap::with_capacity(n);
    let mut table = Table::<Model<K, V>>::with_storage(HashMap::new());
    if mode == "P1-typed" {
        table = Table::with_storage(std::mem::take(&mut map));
    }
    let shared = !matches!(mode, "P1-hash" | "P1-typed");
    let (mut w, r) = share_table(Table::<Model<K, V>>::with_storage(if shared {
        std::mem::take(&mut map)
    } else {
        HashMap::new()
    }));
    let mut subs: Vec<_> = (0..c.subs)
        .map(|_| {
            let mut s = r.subscribe(NonZeroUsize::new(n).unwrap()).unwrap();
            s.resync(|_, _| {}).unwrap();
            s
        })
        .collect();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut version = 0;
    let hot = mode == "P3-hot";
    let distinct = if hot { n.min(16) } else { n };
    for op in ["insert", "update", "query", "delete"] {
        if hot && op != "update" {
            continue;
        }
        metrics::take();
        CLONES.take();
        HASHES.take();
        #[cfg(feature = "bench-profile")]
        metrics::profile();
        let cpu_start = cpu();
        let start = Instant::now();
        if mode == "P1-hash" {
            for i in 0..n {
                match op {
                    "insert" => {
                        black_box(map.insert(key(i), val(i)));
                    }
                    "update" => {
                        black_box(map.insert(key(i), val(i + 1)));
                    }
                    "query" => {
                        black_box(map.get(&key(i)).unwrap());
                    }
                    _ => {
                        black_box(map.remove(&key(i)).unwrap());
                    }
                }
            }
        } else if mode == "P1-typed" {
            for i in 0..n {
                match op {
                    "insert" => table.insert(key(i), val(i)).unwrap(),
                    "update" => table.update(key(i), val(i + 1)).unwrap(),
                    "query" => {
                        black_box(table.get(&key(i)).unwrap());
                    }
                    _ => {
                        black_box(table.remove(&key(i)).unwrap());
                    }
                }
            }
        } else if mode == "P1-single" {
            for i in 0..n {
                match op {
                    "insert" => w.insert(key(i), val(i)).unwrap(),
                    "update" => w.update(key(i), val(i + 1)).unwrap(),
                    "query" => {
                        r.with_entry(&key(i), |v| {
                            black_box(v.unwrap());
                        })
                        .unwrap();
                    }
                    _ => {
                        black_box(w.remove(&key(i)).unwrap().unwrap());
                    }
                }
            }
        } else {
            for base in (0..n).step_by(c.batch) {
                let range = base..n.min(base + c.batch);
                if op == "query" {
                    let keys: Vec<_> = range.map(&key).collect();
                    r.with_entries(&keys, |_, v| {
                        black_box(v.unwrap());
                    })
                    .unwrap();
                } else {
                    let ops = range
                        .map(|i| match op {
                            "insert" => Mutation::Insert(key(i), val(i)),
                            "update" if mode.starts_with("P3") => {
                                Mutation::Upsert(key(i % distinct), val(i + 1))
                            }
                            "update" => Mutation::Update(key(i), val(i + 1)),
                            _ => Mutation::Remove(key(i)),
                        })
                        .collect();
                    black_box(w.apply_batch(ops).unwrap());
                }
            }
        }
        let elapsed = ns(start);
        let spent = cpu() - cpu_start;
        let [reads, writes, snapshots, records, notify] = metrics::take();
        let mut fields = json!({"thread_cpu_ns":spent,"key_bytes":size_of::<K>(),"entry_bytes":size_of::<V>(),
            "reads":reads,"writes":writes,"snapshots":snapshots,"records":records,"notify":notify});
        if mode.starts_with("P3") {
            fields["clones"] = json!(CLONES.take());
            fields["hashes"] = json!(HASHES.take());
        }
        #[cfg(feature = "bench-profile")]
        for (name, value) in [
            "wait_ns",
            "held_ns",
            "registry_ns",
            "publish_ns",
            "notify_ns",
            "inserts",
            "growths",
            "growth_ns",
            "vector_growths",
        ]
        .into_iter()
        .zip(metrics::profile())
        {
            fields[name] = json!(value);
        }
        emit(op, n, elapsed, vec![], fields.take());
        if shared && op != "query" {
            version += n as u64;
            assert_eq!(r.version().unwrap(), version);
            for s in &mut subs {
                let SubscriptionUpdate::Changes { keys, version: v } =
                    rt.block_on(s.next()).unwrap()
                else {
                    panic!()
                };
                assert_eq!((keys.len(), v), (distinct, version));
                assert!((0..distinct).all(|i| keys.contains(&key(i))));
            }
        }
        for i in 0..distinct {
            let expected = match op {
                "insert" => Some(val(i)),
                "delete" => None,
                _ => Some(val(i + 1 + (n - 1 - i) / distinct * distinct)),
            };
            if shared {
                r.with_entry(&key(i), |v| assert_eq!(v, expected.as_ref()))
                    .unwrap();
            } else if mode == "P1-hash" {
                assert_eq!(map.get(&key(i)), expected.as_ref());
            } else {
                assert_eq!(table.get(&key(i)), expected.as_ref());
            }
        }
    }
}

// Separate calibration, not an attribution of allocator time inside the table.
fn temporaries(c: Case) {
    use std::hash::BuildHasher;
    let hash = std::collections::hash_map::RandomState::new();
    let start = Instant::now();
    for i in 0..c.n {
        black_box(hash.hash_one(black_box(i)));
    }
    emit("hash_one", c.n, ns(start), vec![], json!({}));
    let start = Instant::now();
    for i in 0..c.n {
        black_box(*black_box(&i));
    }
    emit("copy_word", c.n, ns(start), vec![], json!({}));
    for paired in [false, true] {
        let start = Instant::now();
        for base in (0..c.n).step_by(c.batch) {
            let len = c.batch.min(c.n - base);
            if paired {
                let ops: Vec<_> = (0..len).map(|i| Mutation::Upsert(i, base + i)).collect();
                let outcomes: Vec<_> = (0..len).map(|i| Outcome::Upserted(Some(i))).collect();
                black_box((ops, outcomes));
            } else {
                for i in 0..len {
                    black_box((Mutation::Upsert(i, base + i), Outcome::Upserted(Some(i))));
                }
            }
        }
        emit(
            if paired { "vectors" } else { "stack" },
            c.n,
            ns(start),
            vec![],
            json!({}),
        );
    }
}
