//! Built unchanged against each archived workspace.
#[cfg(not(t22))]
use nos_platform::config::tables::*;
use nos_platform::data::*;
#[cfg(not(t22))]
use std::collections::{BTreeMap, HashMap};
use std::{hint::black_box, num::NonZeroUsize, time::Instant};
struct A;
#[cfg(not(t22))]
struct B;
impl TableSpec for A {
    type Key = u64;
    type Entry = u64;
    const NAME: &'static str = "a";
}
#[cfg(not(t22))]
impl TableSpec for B {
    type Key = u64;
    type Entry = u64;
    const NAME: &'static str = "b";
}
fn main() {
    let n = 1000000;
    #[cfg(not(t22))]
    let pairs = (0..n).map(|x| (x, 1));
    let (mut w, r) = share_table(Table::<A>::new());
    let mut s = r.subscribe(NonZeroUsize::MIN).unwrap();
    s.resync(|_, _| {}).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let ops = |i| i * 7919 % n;
    let start = Instant::now();
    for i in 0..50000 {
        w.upsert(ops(i), i).unwrap();
        black_box(rt.block_on(s.next()).unwrap());
    }
    println!("operational,{}", start.elapsed().as_nanos() / 50000);
    #[cfg(not(t22))]
    {
        let mut b = ConfigTables::default();
        let a = b
            .register::<A, _>(pairs.clone().collect::<HashMap<_, _>>(), |_, _| Ok(()))
            .unwrap();
        let t = b
            .register::<B, _>(pairs.collect::<BTreeMap<_, _>>(), |_, _| Ok(()))
            .unwrap();
        let c = b.freeze().unwrap();
        let a = c.table(&a).unwrap();
        let t = c.table(&t).unwrap();
        // Batch timing avoids quantizing every read to a 40ns clock tick.
        for op in ["hot_read", "spread_read"] {
            let start = Instant::now();
            for i in 0..n {
                let k = if op == "hot_read" { 1 } else { ops(i) };
                black_box(a.with_entry(&k, |v| v.copied()).unwrap());
            }
            println!("{op},{}", start.elapsed().as_nanos() / u128::from(n));
        }
        for op in ["begin", "edit", "running", "single", "cross"] {
            let mut ns = vec![];
            for i in 0..50000 {
                let k = ops(i);
                let v = Some(2 + i + if op == "cross" { n } else { 0 });
                let start = Instant::now();
                match op {
                    "begin" => {
                        black_box(c.begin());
                    }
                    "edit" => {
                        let mut tx = c.begin();
                        tx.edit(&a, k, v).unwrap();
                        black_box(tx);
                    }
                    "running" => {
                        black_box(a.with_entry(&k, |v| v.copied()).unwrap());
                    }
                    _ => {
                        let mut tx = c.begin();
                        tx.edit(&a, k, v).unwrap();
                        if op == "cross" {
                            tx.edit(&t, k, v).unwrap()
                        }
                        let start = Instant::now();
                        let result = c.commit(&mut tx).unwrap();
                        ns.push(start.elapsed().as_nanos());
                        assert!(result.changed > 0);
                        continue;
                    }
                }
                ns.push(start.elapsed().as_nanos());
            }
            ns.sort_unstable();
            println!("{op},{}", ns[25000]);
        }
    }
}
