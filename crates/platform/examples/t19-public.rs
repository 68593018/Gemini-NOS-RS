#[path = "../../../tools/t19/measure.rs"]
mod measure;
use measure::*;
use nos_platform::data::*;

fn main() {
    let args = arguments();
    match args[0].as_str() {
        "read" if args[1] == "small" => run::<u64>(&args),
        "read" => run::<String>(&args),
        _ => notifications(&args),
    }
}

fn open<V: Value>() -> (WriteHandle<Rows<V>>, Reader<Rows<V>>) {
    let mut tables = Tables::new();
    let w = tables.create::<Rows<V>>().unwrap();
    let request = tables.require::<Rows<V>>();
    let r = tables.prepare().unwrap().reader(&request).unwrap();
    (w, r)
}

fn run<V: Value>(args: &[String]) {
    let (w, r) = open::<V>();
    if args.len() == 6 {
        assert_eq!(args[5], "clone");
        read_load(args, w, |k| {
            std::hint::black_box(r.get_cloned(k).unwrap().unwrap()).field()
        });
    } else {
        read_load(args, w, |k| {
            r.with_entry(k, |entry| entry.unwrap().field()).unwrap()
        });
    }
}
