// Same Release caller against the two revisions. Amortize coarse clocks over
// commits only. Prebuild disjoint candidates to keep edit time out of samples.
use nos_platform::{config::tables::*, data::TableSpec};
use std::{collections::HashMap, time::Instant};
struct Rows;
impl TableSpec for Rows {
    type Key = u64;
    type Entry = u64;
    const NAME: &'static str = "rows";
}
fn main() {
    for n in [1_000, 10_000, 100_000, 1_000_000] {
        let mut b = ConfigTables::default();
        let token = b
            .register::<Rows, _>((0..n).map(|i| (i, 0)).collect::<HashMap<_, _>>(), |_, _| {
                Ok(())
            })
            .unwrap();
        let c = b.freeze().unwrap();
        let t = c.table(&token).unwrap();
        let mut value = 0;
        for k in [1, 10, 100, 1000] {
            let count = (n / k).min(256).min(4096 / k);
            let mut groups = Vec::new();
            for step in 0..64 {
                value += 1;
                let mut txs: Vec<_> = (0..count)
                    .map(|i| {
                        let mut tx = c.begin();
                        for j in 0..k {
                            let key = ((step * count * k + i * k + j) * 7919) % n;
                            tx.edit(&t, key, Some(value)).unwrap();
                        }
                        tx
                    })
                    .collect();
                let start = Instant::now();
                for tx in &mut txs {
                    assert_eq!(c.commit(tx).unwrap().changed, k as usize);
                }
                groups.push(start.elapsed().as_nanos() / u128::from(count));
            }
            groups.sort_unstable();
            println!("batch-{n}-{k},{}", groups[32]);
        }
    }
}
