mod legacy;
use legacy::baseline;
use std::{hint::black_box, time::Instant};
fn main() {
    for n in [1000, 10000, 100000, 1000000] {
        let old = baseline(n);
        for round in 0..4 {
            let reps = (5000000 / n).max(10);
            let mut total = 0;
            for _ in 0..reps {
                let t = Instant::now();
                let tx = black_box(old.begin());
                total += t.elapsed().as_nanos();
                drop(tx);
            }
            println!("{n},{round},{}", total / reps as u128);
        }
    }
}
