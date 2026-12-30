//! Linux Release probe. No allocation hooks or production instrumentation.
use nos_platform::{config::tables::*, data::TableSpec};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    hint::black_box,
    time::Instant,
};

struct Rows;
impl TableSpec for Rows {
    type Key = u64;
    type Entry = u64;
    const NAME: &'static str = "rows";
}

fn setup(n: u64, tree: bool) -> (ConfigCenter, ConfigTable<Rows>) {
    let mut b = ConfigTables::default();
    let pairs = (1..=n).map(|i| (i, i));
    let check = |k: &u64, v: Option<&u64>| {
        if *k == 0 || v == Some(&0) {
            Err("zero")
        } else {
            Ok(())
        }
    };
    let token = if tree {
        b.register::<Rows, _>(pairs.collect::<BTreeMap<_, _>>(), check)
    } else {
        b.register::<Rows, _>(pairs.collect::<HashMap<_, _>>(), check)
    }
    .unwrap();
    let c = b.freeze().unwrap();
    let table = c.table(&token).unwrap();
    (c, table)
}

fn timed<T>(reps: u64, mut f: impl FnMut(u64) -> T) -> f64 {
    let start = Instant::now();
    for i in 0..reps {
        black_box(f(i));
    }
    start.elapsed().as_nanos() as f64 / reps as f64
}
fn key(i: u64, n: u64) -> u64 {
    (i * 7919 + 17) % n + 1
}

fn measure(n: u64, tree: bool) {
    let (c, t) = setup(n, tree);
    let old = (1..=n)
        .map(|i| (i, i))
        .collect::<std::collections::HashMap<_, _>>();
    let backend = if tree { "tree" } else { "hash" };
    for round in 0..4 {
        let log = |op: &str, k: u64, ns: f64| println!("{backend},{n},{round},{op},{k},{ns:.2}");
        let legacy = || {
            let reps = (5_000_000 / n).max(10);
            let mut begin = 0;
            let mut edit = 0;
            for i in 0..reps {
                let start = Instant::now();
                let mut a = black_box(old.clone());
                begin += start.elapsed().as_nanos();
                a.insert(key(i, n), n + 1);
                black_box(&a);
                edit += start.elapsed().as_nanos();
            }
            log("whole_map_clone", 0, begin as f64 / reps as f64);
            log("whole_map_modify", 1, edit as f64 / reps as f64);
        };
        if round % 2 == 0 {
            legacy()
        }
        let reps = 20000;
        let mut begin = 0;
        for _ in 0..reps {
            let start = Instant::now();
            let a = black_box(c.begin());
            begin += start.elapsed().as_nanos();
            a.cancel();
        }
        log("begin", 0, begin as f64 / reps as f64);
        for op in ["add", "modify", "delete"] {
            let mut edit = 0;
            let mut total = 0;
            for i in 0..reps {
                let k = key(i, n) + if op == "add" { n } else { 0 };
                let value = (op != "delete").then_some(n + 1);
                let start = Instant::now();
                let mut a = black_box(c.begin());
                let mid = Instant::now();
                a.edit(&t, k, value).unwrap();
                black_box(&a);
                let end = Instant::now();
                edit += (end - mid).as_nanos();
                total += (end - start).as_nanos();
            }
            log(op, 1, edit as f64 / reps as f64);
            if op == "modify" {
                log("modify_total", 1, total as f64 / reps as f64)
            }
        }
        let mut a = c.begin();
        a.edit(&t, 1, Some(n + 1)).unwrap();
        log(
            "repeat",
            1,
            timed(reps, |i| a.edit(&t, 1, Some(n + i + 2)).unwrap()),
        );
        log(
            "hit",
            1,
            timed(reps, |_| {
                a.with_entry(&t, &black_box(1), |v| v.copied()).unwrap()
            }),
        );
        log(
            "fallback",
            1,
            timed(reps, |i| {
                a.with_entry(&t, &(key(i, n - 1) + 1), |v| v.copied())
                    .unwrap()
            }),
        );
        for k in [1, 10, 100, 1000] {
            let reps = 20000 / k;
            let mut cancel = 0;
            let mut edit = 0;
            for j in 0..reps {
                let mut a = c.begin();
                let start = Instant::now();
                for i in 0..k {
                    a.edit(&t, key(j * k + i, n), Some(n + 1)).unwrap()
                }
                edit += start.elapsed().as_nanos();
                assert_eq!(a.len(), k as usize);
                let start = Instant::now();
                a.cancel();
                cancel += start.elapsed().as_nanos();
            }
            log("batch_edit", k, edit as f64 / reps as f64);
            log("cancel", k, cancel as f64 / reps as f64);
        }
        for count in [1, 4, 16, 32] {
            log(
                "coexist",
                count,
                timed(1000, |_| {
                    (0..count)
                        .map(|i| {
                            let mut a = c.begin();
                            a.edit(&t, 1, Some(n + i + 1)).unwrap();
                            a
                        })
                        .collect::<Vec<_>>()
                }),
            );
        }
        if round % 2 == 1 {
            legacy()
        }
    }
}

fn memory(n: u64, tree: bool, k: u64, count: usize) {
    let sample = |stage: &str| {
        let stats = fs::read_to_string("/proc/self/smaps_rollup").unwrap();
        let kb = |name: &str| {
            stats
                .lines()
                .find(|x| x.starts_with(name))
                .unwrap()
                .split_whitespace()
                .nth(1)
                .unwrap()
                .parse::<u64>()
                .unwrap()
        };
        println!(
            "{tree},{n},{k},{count},{stage},{},{},{}",
            size_of::<Candidate>(),
            kb("Rss:"),
            kb("Pss:")
        );
    };
    sample("base");
    let (c, t) = setup(n, tree);
    sample("running");
    let mut list = Vec::with_capacity(count);
    for _ in 0..count {
        let mut a = c.begin();
        for i in 0..k {
            a.edit(&t, key(i, n), Some(n + 1)).unwrap()
        }
        list.push(a);
    }
    sample("live");
    drop(black_box(list));
    sample("released");
    drop(black_box((c, t)));
    sample("end");
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 5 {
        memory(
            args[1].parse().unwrap(),
            args[2] == "tree",
            args[3].parse().unwrap(),
            args[4].parse().unwrap(),
        );
    } else {
        for n in [1000, 10_000, 100_000, 1_000_000] {
            measure(n, false);
            measure(n, true);
        }
    }
}
