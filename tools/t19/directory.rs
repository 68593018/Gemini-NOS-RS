use nos_platform::data::*;
use std::{any::Any, hint::black_box, time::Instant};

type Lookup = Box<dyn Fn(&Prepared) -> u128>;
#[derive(Default)]
struct Instance {
    tables: Tables,
    owners: Vec<Box<dyn Any>>,
    requests: Vec<Lookup>,
}

fn register(i: &mut Instance, n: usize, timings: &mut Vec<u128>) {
    macro_rules! rows {
        ($($id:literal),*) => {$(
            if $id < n {
                struct Row;
                impl TableSpec for Row {
                    type Key = u32;
                    type Entry = u32;
                    const NAME: &'static str = stringify!($id);
                }
                let start = Instant::now();
                let w = i.tables.create::<Row>().unwrap();
                timings.push(start.elapsed().as_nanos());
                i.owners.push(Box::new(w));
                let request = i.tables.require::<Row>();
                i.requests.push(Box::new(move |ready| {
                    let start = Instant::now();
                    let reader = ready.reader(&request).unwrap();
                    let time = start.elapsed().as_nanos();
                    black_box(reader);
                    time
                }));
            }
        )*};
    }
    rows!(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
        48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70,
        71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93,
        94, 95, 96, 97, 98, 99
    );
}

fn memory(stage: &str) {
    let rollup = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    let kb = |key: &str| {
        rollup
            .lines()
            .find(|l| l.starts_with(key))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse::<usize>()
            .unwrap()
    };
    println!(
        r#"{{"stage":"{stage}","rss_kib":{},"pss_kib":{}}}"#,
        kb("Rss:"),
        kb("Pss:")
    );
}

fn main() {
    let mut args = std::env::args()
        .skip(1)
        .map(|a| a.parse::<usize>().unwrap());
    let n = args.next().unwrap();
    let count = args.next().unwrap();
    let mut instances: Vec<_> = (0..count).map(|_| Instance::default()).collect();
    let mut create = Vec::with_capacity(n * count);
    let mut prepare = Vec::with_capacity(count);
    let mut get = Vec::with_capacity(n * count);
    let mut frozen = Vec::with_capacity(count);
    memory("empty");
    for i in &mut instances {
        register(i, n, &mut create);
    }
    memory("registered");
    for i in &mut instances {
        let tables = std::mem::take(&mut i.tables);
        let start = Instant::now();
        let ready = tables.prepare().unwrap();
        prepare.push(start.elapsed().as_nanos());
        frozen.push(ready);
    }
    memory("prepared");
    for (i, ready) in instances.iter().zip(&frozen) {
        assert_eq!(i.requests.len(), n);
        get.extend(i.requests.iter().map(|lookup| lookup(ready)));
    }
    println!(r#"{{"create_ns":{create:?},"prepare_ns":{prepare:?},"reader_ns":{get:?}}}"#);
}
