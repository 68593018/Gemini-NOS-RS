include!("basic.rs");
fn main() {
    let mut args = std::env::args().skip(1);
    let kind = args.next().unwrap();
    let n = args.next().unwrap().parse().unwrap();
    match kind.as_str() {
        "rib" => measure::<RibTable, _>(std::collections::HashMap::new(), n, entry),
        "fib" => measure::<FibTable, _>(std::collections::HashMap::new(), n, confirmed),
        _ => panic!(),
    }
}
