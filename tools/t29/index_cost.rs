//! Isolate the added gateway dependency set from Route temporaries and allocator reuse.
use nos_model_route::{Prefix, StaticRoute};
use std::{collections::BTreeSet, net::Ipv4Addr};

fn pss() -> i64 {
    std::fs::read_to_string("/proc/self/smaps_rollup")
        .unwrap()
        .lines()
        .find_map(|l| l.strip_prefix("Pss:"))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

fn main() {
    let n: u32 = std::env::args().nth(1).unwrap().parse().unwrap();
    let keys: Vec<_> = (0..n)
        .map(|i| StaticRoute {
            destination: Prefix::new((0x0a000000 + i).into(), 32).unwrap(),
            gateway: Ipv4Addr::new(192, 0, 2, 2),
        })
        .collect();
    let before = pss();
    let gateways: BTreeSet<_> = keys.iter().map(|r| (r.gateway, r.destination)).collect();
    assert_eq!(gateways.len(), n as usize);
    let after = pss();
    println!("{n},{before},{after},{}", after - before);
    std::hint::black_box((&keys, &gateways));
}
