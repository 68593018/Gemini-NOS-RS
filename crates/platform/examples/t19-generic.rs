//! The same measurement entry point is compiled against both revisions.
#[path = "../../../tools/t19/measure.rs"]
mod measure;
use measure::*;
use nos_platform::data::*;

fn main() {
    let args = arguments();
    if args[0] == "read" {
        if args[1] == "small" {
            run::<u64>(&args);
        } else {
            run::<String>(&args);
        }
    } else {
        notifications(&args);
    }
}

fn open<V: Value>() -> (WriteHandle<Rows<V>>, ReadHandle<Rows<V>>) {
    share_table(Table::<Rows<V>>::new())
}

fn run<V: Value>(args: &[String]) {
    let (writer, reader) = open::<V>();
    read_load(args, writer, |key| {
        reader.with_entry(key, |e| e.unwrap().field()).unwrap()
    });
}
