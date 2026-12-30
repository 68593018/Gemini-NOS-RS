// Same probe compiled against the two independent source trees.
use nos_model_forwarding::{Confirmed, FibTable};
use nos_model_route::{Entry, NextHop, Prefix, RibTable, Source};
use nos_platform::data::{Mutation, Storage, Table, TableSpec, share_table};
use std::{hint::black_box, time::Instant};

pub fn key(i: u32) -> Prefix {
    Prefix::new((0x0a000000 + i).into(), 32).unwrap()
}
pub fn entry(p: Prefix, index: u32) -> Entry {
    Entry {
        destination: p,
        source: Source::Static,
        next_hop: NextHop {
            gateway: Some([10, 0, 12, 2].into()),
            interface: "link12".into(),
            index,
        },
    }
}
pub fn confirmed(p: Prefix, index: u32) -> Confirmed {
    Confirmed {
        path: entry(p, index),
        table: 254,
        protocol: 242,
        metric: 4242,
    }
}
pub fn metric(name: &str, v: u128) {
    println!("{name},{v}")
}
fn memory(label: &str) {
    for line in std::fs::read_to_string("/proc/self/smaps_rollup")
        .unwrap()
        .lines()
    {
        let mut fields = line.split_whitespace();
        if let Some(k @ ("Rss:" | "Pss:")) = fields.next() {
            metric(
                &format!("{label}_{}", k.trim_end_matches(':')),
                fields.next().unwrap().parse().unwrap(),
            );
        }
    }
}
pub fn measure<S: TableSpec<Key = Prefix>, B: Storage<Key = Prefix, Entry = S::Entry>>(
    mut store: B,
    n: u32,
    make: fn(Prefix, u32) -> S::Entry,
) {
    memory("empty");
    let t = Instant::now();
    for i in 0..n {
        let p = key(i);
        assert!(store.insert(p, make(p, 1)).is_none());
    }
    metric("build", t.elapsed().as_nanos());
    memory("full");
    let keys: Vec<_> = (0..1000).map(|i| key(n + i)).collect();
    for (op, name) in ["insert", "update", "delete"].iter().enumerate() {
        let data: Vec<_> = keys.iter().map(|p| (*p, make(*p, 2))).collect();
        let t = Instant::now();
        for (p, v) in data {
            let found = if op == 2 {
                store.remove(&p)
            } else {
                store.insert(p, v)
            };
            assert_eq!(found.is_some(), op != 0);
        }
        metric(name, t.elapsed().as_nanos() / 1000);
    }
    let t = Instant::now();
    for i in 0..20000 {
        black_box(store.get(&key(i * 7919 % n)).unwrap());
    }
    metric("exact", t.elapsed().as_nanos() / 20000);
    let t = Instant::now();
    let mut count = 0;
    for pair in store.iter() {
        black_box(pair);
        count += 1;
    }
    assert_eq!(count, n);
    metric("walk", t.elapsed().as_nanos());
    let (mut w, r) = share_table(Table::<S, _>::with_storage(store));
    let mut sub = r.subscribe(1024.try_into().unwrap()).unwrap();
    let mut seen = 0;
    let t = Instant::now();
    assert_eq!(
        sub.resync(|_, v| {
            black_box(v);
            seen += 1
        })
        .unwrap(),
        0
    );
    metric("resync", t.elapsed().as_nanos());
    assert_eq!(seen, n);
    let t = Instant::now();
    for i in 0..20000 {
        r.with_entry(&key(i * 7919 % n), |v| {
            black_box(v.unwrap());
        })
        .unwrap();
    }
    metric("handle_exact", t.elapsed().as_nanos() / 20000);
    for (op, name) in ["batch_insert", "batch_update", "batch_delete"]
        .iter()
        .enumerate()
    {
        let ops = keys
            .iter()
            .map(|&p| match op {
                0 => Mutation::Insert(p, make(p, 1)),
                1 => Mutation::Update(p, make(p, 2)),
                _ => Mutation::Remove(p),
            })
            .collect();
        let t = Instant::now();
        let outcomes = w.apply_batch(ops).unwrap();
        metric(name, t.elapsed().as_nanos());
        assert_eq!(outcomes.len(), 1000);
        assert_eq!(r.version().unwrap(), 1000 * (op + 1) as u64);
    }
    assert_eq!(r.len().unwrap(), n as usize);
    let mut sum = 0u64;
    r.with_all(|p, _| sum += u64::from(u32::from(p.network())))
        .unwrap();
    assert_eq!(sum, (0..n).map(|i| 0x0a000000 + u64::from(i)).sum::<u64>());
    metric("checksum", sum.into());
}
