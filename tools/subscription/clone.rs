//! Standalone supplemental diagnostic. Compile with rustc -O.
use std::{collections::HashMap, hint::black_box, time::Instant};

fn measure<V: Clone>(n: usize, kind: &str, make: impl Fn(usize) -> V) {
    let table: HashMap<_, _> = (0..n).map(|i| (i, make(i))).collect();
    for trial in 0..=3 {
        let mut view = Vec::with_capacity(n);
        let start = Instant::now();
        for (k, v) in &table {
            view.push((*k, v.clone()));
        }
        let capture = start.elapsed().as_nanos();
        assert_eq!(black_box(&view).len(), n);
        let start = Instant::now();
        drop(view);
        println!(
            "{kind},{n},{trial},{capture},{}",
            start.elapsed().as_nanos()
        );
    }
}

fn main() {
    println!("kind,n,trial,capture_ns,drop_ns");
    for n in [100_000, 1_000_000] {
        measure(n, "u64", |i| i as u64);
        measure(n, "heap64", |i| vec![i as u8; 64]);
    }
}
