use nos_platform::data::*;
use std::{hint::black_box, mem::size_of};
struct Rows;
impl TableSpec for Rows {
    type Key = u64;
    type Entry = [u8; 16];
    const NAME: &'static str = "rows";
}
fn pss() -> i64 {
    std::fs::read_to_string("/proc/self/smaps_rollup")
        .unwrap()
        .lines()
        .find(|l| l.starts_with("Pss:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}
fn main() {
    let mut t = Tables::new();
    let _w = t.create::<Rows>().unwrap();
    let q = t.require::<Rows>();
    let r = t.prepare().unwrap().reader(&q).unwrap();
    const N: usize = 1_000_000;
    black_box(pss());
    let before = pss();
    let readers = vec![r; N];
    let after = pss();
    println!(
        "{N},{before},{after},{:.3},{},{},{},{},{},{}",
        (after - before) as f64 * 1024.0 / N as f64,
        size_of::<Reader<Rows>>(),
        size_of::<PublicSubscription<Rows>>(),
        size_of::<ReadHandle<Rows>>(),
        size_of::<Subscription<Rows>>(),
        size_of::<Tables>(),
        size_of::<Prepared>()
    );
    black_box(readers);
}
