//! Standalone Release benchmark. Keys and sorted cursor fixtures are prepared outside timings.
use nos_platform::data::*;
use std::{
    collections::{BTreeMap, HashMap},
    hint::black_box,
    num::NonZeroUsize as Size,
    ops::Bound::*,
    time::Instant,
};
mod key;
use key::*;
type Trie<const W: u16> = PatriciaTrie<Net<W>, u64>;

fn memory() -> (i64, i64) {
    let s = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    let field = |k: &str| {
        s.lines()
            .find(|l| l.starts_with(k))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    };
    (field("Rss:"), field("Pss:"))
}
fn measure(op: &str, n: usize, mut f: impl FnMut(usize)) {
    let start = Instant::now();
    for i in 0..n {
        f(i)
    }
    let ns = start.elapsed().as_nanos() as f64 / n as f64;
    println!("{op},{n},{ns:.3},{:.1}", 1e9 / ns)
}
fn keys<const W: u16>(n: usize, dist: &str) -> Vec<Net<W>> {
    (0..n)
        .map(|i| {
            if dist == "shared" {
                return Net::host(i as u128);
            }
            let x = (i as u32).wrapping_mul(2654435761);
            let bits = ((x as u128 & 0x7fffffff) << 96) | ((x as u128 * 6364136223846793005) << 1);
            let len = if dist == "mixed" {
                if W == 32 {
                    [16, 20, 22, 23, 24, 24, 24, 24, 24, 25][i % 10]
                } else {
                    [32, 32, 36, 40, 44, 48, 48, 48, 48, 64][i % 10]
                }
            } else {
                W
            };
            Net::new(bits, len)
        })
        .collect()
}
fn basic<const W: u16, B: Storage<Key = Net<W>, Entry = u64> + Default>(keys: &[Net<W>]) {
    let mut t = B::default();
    let n = keys.len();
    let mem = memory();
    let start = Instant::now();
    for &k in keys {
        t.insert(k, 1);
    }
    let elapsed = start.elapsed().as_nanos();
    let full = memory();
    assert_eq!(t.len(), n);
    println!("build,{n},{:.3},{}", elapsed as f64 / n as f64, elapsed);
    let m = n.min(50000);
    measure("get", m, |i| assert_eq!(t.get(&keys[i]), Some(&1)));
    measure("replace", m, |i| assert_eq!(t.insert(keys[i], 2), Some(1)));
    measure("scan", 3, |_| {
        assert_eq!(
            t.iter().map(|(_, v)| black_box(*v)).sum::<u64>(),
            (n + m) as u64
        )
    });
    measure("remove", m, |i| assert_eq!(t.remove(&keys[i]), Some(2)));
    measure("insert", m, |i| assert!(t.insert(keys[i], 1).is_none()));
    for k in &keys[n / 10..] {
        t.remove(k);
    }
    let after = memory();
    println!(
        "memory,{},{} ,{},{},{},{},{}",
        t.len(),
        mem.0,
        mem.1,
        full.0,
        full.1,
        after.0,
        after.1
    );
}
fn ordered<
    const W: u16,
    B: OrderedStorage<Key = Net<W>, Entry = u64> + Default + Send + Sync + 'static,
>(
    keys: &[Net<W>],
) {
    let mut t = B::default();
    for &k in keys {
        t.insert(k, 1);
    }
    let mut sorted = keys.to_vec();
    sorted.sort_unstable();
    let n = keys.len();
    let deleted = sorted.remove(n / 3);
    t.remove(&deleted);
    let root = Net::new(0, 1);
    let hi = root.last();
    for (pos, k) in [
        ("head", root),
        ("mid", sorted[n / 2]),
        ("tail", sorted[n - 1026]),
        ("deleted", deleted),
    ] {
        let idx = sorted.partition_point(|a| a <= &k);
        let lower = sorted.partition_point(|a| a < &k);
        measure(&format!("seek-{pos}"), 5000, |_| {
            assert_eq!(t.seek(black_box(&k)).unwrap().0, &sorted[lower])
        });
        measure(&format!("next-{pos}"), 5000, |_| {
            assert_eq!(t.next(black_box(&k)).unwrap().0, &sorted[idx])
        });
        for size in [64, 256, 1024] {
            measure(&format!("range-{pos}-{size}"), 200, |_| {
                assert_eq!(
                    t.range((Excluded(&k), Included(&hi)))
                        .take(size)
                        .last()
                        .unwrap()
                        .0,
                    &sorted[idx + size - 1]
                )
            });
        }
    }
    let mut tables = Tables::new();
    let req = tables.require_ordered::<Nets<W>>();
    let mut w = tables.create_ordered::<Nets<W>, _>(t).unwrap();
    let r = tables.prepare().unwrap().reader(&req).unwrap();
    for (pos, k) in [
        ("head", root),
        ("mid", sorted[n / 2]),
        ("tail", sorted[n - 1026]),
        ("deleted", deleted),
    ] {
        let idx = sorted.partition_point(|a| a <= &k);
        for size in [64, 256, 1024] {
            for (label, bounds) in [
                ("page", (Unbounded, Unbounded)),
                ("sub", (Excluded(&root), Included(&hi))),
            ] {
                measure(&format!("{label}-{pos}-{size}"), 200, |_| {
                    let p = r
                        .page(bounds, Some(&k), Size::new(size).unwrap(), |_, v| {
                            black_box(v);
                        })
                        .unwrap();
                    assert_eq!(p.last_key, Some(sorted[idx + size - 1]));
                });
            }
        }
    }
    measure("ordered-seek", 20000, |i| {
        r.seek(&keys[i % n], |p| {
            black_box(p);
        })
        .unwrap()
    });
    batches(&mut w, &sorted)
}
fn batches<const W: u16, B: Storage<Key = Net<W>, Entry = u64>>(
    w: &mut WriteHandle<Nets<W>, B>,
    keys: &[Net<W>],
) {
    measure("batch32", 1000, |i| {
        let start = i * 32 % (keys.len() - 32);
        black_box(
            w.apply_batch(
                keys[start..start + 32]
                    .iter()
                    .map(|&k| Mutation::Update(k, 2))
                    .collect(),
            )
            .unwrap(),
        );
    });
}
fn prefix<const W: u16>(keys: &[Net<W>]) {
    let mut t = Trie::default();
    for &k in keys {
        t.insert(k, 1);
    }
    let n = keys.len();
    println!("unique,{},0,0", t.len());
    let miss = Net::new(1 << 127, W);
    measure("miss", 20000, |_| {
        assert!(t.longest_match(black_box(&miss)).is_none())
    });
    measure("lpm", 50000, |i| {
        assert_eq!(t.longest_match(&keys[i % n]).unwrap().0, &keys[i % n])
    });
    for d in 0..=4 {
        t.insert(Net::new(0, d), 0);
    }
    measure("default", 20000, |_| {
        assert_eq!(t.longest_match(black_box(&miss)).unwrap().0.1, 0)
    });
    let q = Net::host(0);
    measure("parent", 20000, |_| {
        assert!(t.parent(black_box(&q)).is_some())
    });
    measure("ancestors", 20000, |_| {
        assert!(t.ancestors(black_box(&q)).count() >= 5)
    });
    measure("desc", 20000, |i| {
        black_box(t.descendants(&Net::new(keys[i % n].0, 12)).next());
    });
    measure("native", 50000, |i| assert!(t.contains(&keys[i % n])));
    let mut tables = Tables::new();
    let a = tables.require::<Nets<W>>();
    let b = tables.require_prefix::<Nets<W>>();
    let _w = tables.create_ordered_prefix::<Nets<W>, _>(t).unwrap();
    let p = tables.prepare().unwrap();
    let r = p.reader(&a).unwrap();
    let f = p.reader(&b).unwrap();
    measure("public", 50000, |i| {
        assert!(r.with_entry(&keys[i % n], |v| v.is_some()).unwrap())
    });
    measure("public-lpm", 50000, |i| {
        f.longest_match(&keys[i % n], |v| assert!(v.is_some()))
            .unwrap()
    });
    let mut s = r.subscribe(Size::MIN).unwrap();
    measure("resync", 3, |_| {
        s.resync(|_, v| {
            black_box(v);
        })
        .unwrap();
    });
}
fn generic<const W: u16>(keys: &[Net<W>]) {
    let mut t = Trie::default();
    for &k in keys {
        t.insert(k, 1);
    }
    let (_w, r) = share_table(Table::<Nets<W>, _>::with_storage(t));
    measure("handle", 50000, |i| {
        assert!(
            r.with_entry(&keys[i % keys.len()], |v| v.is_some())
                .unwrap()
        )
    });
}
fn run<const W: u16>(n: usize, mode: &str, dist: &str) {
    let v = keys::<W>(n, dist);
    match mode {
        "hash" => basic::<W, HashMap<_, _>>(&v),
        "tree" => basic::<W, BTreeMap<_, _>>(&v),
        "trie" => basic::<W, Trie<W>>(&v),
        "ord-tree" => ordered::<W, BTreeMap<_, _>>(&v),
        "ord-trie" => ordered::<W, Trie<W>>(&v),
        "batch-hash" => {
            let (mut w, _) = share_table(Table::<Nets<W>, _>::with_storage(
                v.iter().map(|&k| (k, 1)).collect::<HashMap<_, _>>(),
            ));
            let mut sorted = v;
            sorted.sort_unstable();
            sorted.remove(n / 3);
            batches(&mut w, &sorted);
        }
        "prefix" => prefix(&v),
        "generic" => generic(&v),
        _ => panic!(),
    }
}
#[cfg(profile)]
mod concurrent;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args[2].parse().unwrap();
    match args[1].as_str() {
        "32" => run::<32>(n, &args[3], &args[4]),
        "128" => run::<128>(n, &args[3], &args[4]),
        #[cfg(profile)]
        "load" => concurrent::run(n, &args[3]),
        _ => panic!(),
    }
}
