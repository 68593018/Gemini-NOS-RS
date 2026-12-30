//! Count user-visible Clone calls separately from the timed runs.
use super::*;
use std::cell::Cell;
thread_local! {static COPIES:Cell<usize>=const{Cell::new(0)};}
#[derive(PartialOrd, Ord, Hash, PartialEq, Eq, Debug)]
struct K(u32);
impl Clone for K {
    fn clone(&self) -> Self {
        COPIES.set(COPIES.get() + 1);
        K(self.0)
    }
}
struct Counted;
impl TableSpec for Counted {
    type Key = K;
    type Entry = u32;
    const NAME: &'static str = "counted";
}
pub fn run() {
    let mut t = Tables::new();
    let q = t.require_ordered::<Counted>();
    let mut w = t.create_ordered::<Counted, _>(BTreeMap::new()).unwrap();
    let r = t.prepare().unwrap().reader(&q).unwrap();
    for rows in [0, 37, 1024] {
        for i in 0..rows {
            w.upsert(K(i), i).unwrap();
        }
        for limit in [64, 128, 256, 1024] {
            COPIES.take();
            let page = r
                .page(
                    (Unbounded, Unbounded),
                    None,
                    Size::new(limit).unwrap(),
                    |k, v| assert_eq!(k.0, *v),
                )
                .unwrap();
            assert_eq!(page.count, limit.min(rows as usize));
            assert_eq!(
                page.last_key,
                page.count.checked_sub(1).map(|k| K(k as u32))
            );
            println!("clones-{rows}-{limit},{},{}", page.count, COPIES.take());
        }
    }
}
