//! Standalone Release harness. Each process runs one case selected by the driver.
use nos_platform::data::*;
use serde_json::json;
use std::{
    collections::{BTreeMap, HashMap},
    hint::black_box,
    num::NonZeroUsize as Size,
    ops::Bound::*,
    time::Instant,
};

struct Rows<const WORDS: usize = 1>;
impl<const W: usize> TableSpec for Rows<W> {
    type Key = u64;
    type Entry = [u64; W];
    const NAME: &'static str = "benchmark";
}
type Tree<const W: usize = 1> = BTreeMap<u64, [u64; W]>;
type Hash = HashMap<u64, [u64; 1]>;

fn memory() -> (u64, u64) {
    let s = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    let kib = |name: &str| {
        s.lines()
            .find(|line| line.starts_with(name))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    };
    (kib("Rss:"), kib("Pss:"))
}

fn emit(op: &str, n: usize, ns: u128, mut samples: Vec<u64>) {
    samples.sort_unstable();
    let q = |p: usize| samples[(samples.len() * p).div_ceil(1000) - 1];
    println!(
        "{}",
        json!({"op":op,"count":n,"total_ns":ns,"ns":ns as f64/n as f64,
        "ops_s":1e9*n as f64/ns as f64,"samples":samples.len(),"p50":q(500),"p95":q(950),"p99":q(990),"p999":q(999)})
    );
}
fn measure(op: &str, n: usize, mut f: impl FnMut(usize)) {
    let stride = if n >= 50000 { 64 } else { 1 };
    let mut times = Vec::with_capacity(n.div_ceil(stride));
    let start = Instant::now();
    for i in 0..n {
        if i % stride == 0 {
            let t = Instant::now();
            f(i);
            times.push(t.elapsed().as_nanos() as u64);
        } else {
            f(i);
        }
    }
    emit(op, n, start.elapsed().as_nanos(), times);
}
fn keys(n: usize, random: bool) -> Vec<u64> {
    let mut keys: Vec<_> = (0..n as u64).collect();
    if random {
        let mut seed = 42u64;
        for i in (1..n).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            keys.swap(i, ((seed >> 16) as usize) % (i + 1));
        }
    }
    keys
}

fn basic<B: Storage<Key = u64, Entry = [u64; 1]> + Default>(n: usize, random: bool) {
    let seq = keys(n, random);
    let mut b = B::default();
    let (rss, pss) = memory();
    let start = Instant::now();
    for &k in &seq {
        assert!(b.insert(k, [k]).is_none());
    }
    let ns = start.elapsed().as_nanos();
    let (r, p) = memory();
    println!(
        "{}",
        json!({"op":"build","count":n,"total_ns":ns,"ns":ns as f64/n as f64,
        "rss":r,"pss":p,"base_rss":rss,"base_pss":pss})
    );
    assert_eq!(b.len(), n);
    measure("get", n.max(200000), |i| {
        black_box(b.get(&seq[i % n]).unwrap()[0]);
    });
    measure("update", n, |i| {
        let k = seq[i];
        assert_eq!(b.insert(k, [k + 1]), Some([k]));
    });
    measure("iterate", (2_000_000 / n).max(4), |_| {
        let s = b.iter().map(|(_, v)| v[0]).sum::<u64>();
        assert_eq!(black_box(s), (n * (n + 1) / 2) as u64);
    });
    measure("remove", n, |i| {
        let k = seq[i];
        assert_eq!(b.remove(&k), Some([k + 1]));
    });
    assert!(b.is_empty());
    let mut fresh = B::default();
    measure("insert", n, |i| {
        let k = seq[i];
        assert_eq!(fresh.insert(k, [k]), None);
    });
    drop(b);
    let (mut writer, reader) = share_table(Table::<Rows, B>::with_storage(fresh));
    measure("batch32", n.div_ceil(32), |i| {
        let ops = seq[i * 32..n.min(i * 32 + 32)]
            .iter()
            .map(|&k| Mutation::Update(k, [k + 2]))
            .collect();
        black_box(writer.apply_batch(ops).unwrap());
    });
    assert_eq!(reader.version(), Ok(n as u64));
}

fn ordered(n: usize, public: bool) {
    let tree: Tree = (0..n as u64).map(|i| (i, [i])).collect();
    let mut tables = Tables::new();
    let req = tables.require_ordered::<Rows>();
    let mut raw = Some(tree);
    let _w = public.then(|| {
        tables
            .create_ordered::<Rows, _>(raw.take().unwrap())
            .unwrap()
    });
    let reader = public.then(|| tables.prepare().unwrap().reader(&req).unwrap());
    for pos in ["head", "middle", "tail"] {
        let offset = |width: usize| match pos {
            "head" => 0,
            "middle" => (n - width) / 2,
            _ => n - width,
        } as u64;
        let key = offset(2);
        for strict in [false, true] {
            let label = if strict { "next" } else { "seek" };
            measure(&format!("{label}-{pos}"), 50000, |_| {
                let k = black_box(key);
                let mut result = None;
                if let Some(ref r) = reader {
                    let visit = |v: Option<(&u64, &[u64; 1])>| result = Some(v.unwrap().1[0]);
                    if strict {
                        r.next(&k, visit)
                    } else {
                        r.seek(&k, visit)
                    }
                    .unwrap();
                } else {
                    let lo = if strict { Excluded(&k) } else { Included(&k) };
                    result = Some(
                        raw.as_ref()
                            .unwrap()
                            .range::<u64, _>((lo, Unbounded))
                            .next()
                            .unwrap()
                            .1[0],
                    );
                }
                assert_eq!(result, Some(key + u64::from(strict)));
            });
        }
        for width in [64, 256, 1024] {
            let available = width.min(n);
            let start = offset(available);
            let last = start.checked_sub(1);
            let end = start + available as u64;
            for page in [false, true] {
                let label = if page { "page" } else { "range" };
                measure(&format!("{label}-{pos}-{width}"), 1000, |_| {
                    let mut sum = 0;
                    let mut visit = |k: &u64, v: &[u64; 1]| {
                        sum += black_box(*k + v[0]);
                    };
                    let lo = black_box(start);
                    let count = if let Some(ref r) = reader {
                        let size = Size::new(width).unwrap();
                        if page {
                            let p = r
                                .page(
                                    (Unbounded, Unbounded),
                                    black_box(last.as_ref()),
                                    size,
                                    visit,
                                )
                                .unwrap();
                            assert_eq!(p.last_key, Some(end - 1));
                            p.count
                        } else {
                            r.range((Included(&lo), Excluded(&end)), size, visit)
                                .unwrap()
                        }
                    } else {
                        let bounds = if page {
                            (last.as_ref().map_or(Unbounded, Excluded), Unbounded)
                        } else {
                            (Included(&lo), Excluded(&end))
                        };
                        let mut count = 0;
                        for (k, v) in raw.as_ref().unwrap().range::<u64, _>(bounds).take(width) {
                            visit(k, v);
                            count += 1;
                        }
                        count
                    };
                    assert_eq!(count, available);
                    assert_eq!(sum, (start + end - 1) * available as u64);
                });
            }
        }
    }
}

fn readers<const W: usize>(n: usize, path: &str) {
    let seq = keys(n, true);
    let tree: Tree<W> = (0..n as u64).map(|k| (k, [k; W])).collect();
    let mut t = Tables::new();
    let q = t.require::<Rows<W>>();
    let make = || seq.iter().cycle().take(250000);
    let mut it = make();
    let mut key = || *it.next().unwrap();
    if path == "generic" {
        let (_w, r) = share_table(Table::<Rows<W>, _>::with_storage(tree));
        measure("lookup", 250000, |_| {
            let k = key();
            assert_eq!(r.with_entry(&k, |v| v.unwrap()[0]), Ok(k));
        });
        let mut sub = r.subscribe(Size::MIN).unwrap();
        measure("resync", (1_000_000 / n).max(5), |_| {
            let mut sum = 0;
            sub.resync(|_, v| sum += black_box(v[0])).unwrap();
            assert_eq!(sum, (n * (n - 1) / 2) as u64);
        });
    } else {
        let _w = t.create_ordered::<Rows<W>, _>(tree).unwrap();
        let r = t.prepare().unwrap().reader(&q).unwrap();
        if path == "clone" {
            measure("lookup", 250000, |_| {
                let k = key();
                assert_eq!(black_box(r.get_cloned(&k).unwrap().unwrap())[0], k);
            });
        } else {
            measure("lookup", 250000, |_| {
                let k = key();
                assert_eq!(r.with_entry(&k, |v| v.unwrap()[0]), Ok(k));
            });
            let mut sub = r.subscribe(Size::MIN).unwrap();
            measure("resync", (1_000_000 / n).max(5), |_| {
                let mut sum = 0;
                sub.resync(|_, v| sum += black_box(v[0])).unwrap();
                assert_eq!(sum, (n * (n - 1) / 2) as u64);
            });
        }
    }
}

#[cfg(profile)]
mod concurrent;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n = args[2].parse().unwrap();
    let path = args[3].as_str();
    match args[1].as_str() {
        "seq" | "random" => {
            if path == "hash" {
                basic::<Hash>(n, args[1] == "random")
            } else {
                basic::<Tree>(n, args[1] == "random")
            }
        }
        "ordered" => ordered(n, path == "public"),
        "read" => readers::<1>(n, path),
        "large" => readers::<64>(n, path),
        #[cfg(profile)]
        "current" | "multi" => concurrent::run(&args[1], n, path),
        _ => panic!("case"),
    }
}
