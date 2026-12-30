// Compiled only in a temporary archive, using both real Patricia readers.
use super::*;
use nos_model_route::NextHop;
use std::{hint::black_box, time::Instant};

#[test]
fn r2_memory() {
    let key = |i: u32| Prefix::new((0x0a000000 + i).into(), 32).unwrap();
    let entry = |i, gw| Entry {
        destination: key(i),
        source: Source::Static,
        next_hop: NextHop {
            interface: "dummy0".into(),
            index: 1,
            gateway: Some(std::net::Ipv4Addr::new(192, 0, 2, gw)),
        },
    };
    for n in [1000, 10000, 100000, 1000000] {
        let (mut w, rib) = nos_route::create_rib();
        let (mut f, fib) = create_fib();
        for i in 0..n {
            w.upsert(key(i), entry(i, 1)).unwrap();
            f.upsert(key(i), confirmed(entry(i, 1))).unwrap();
        }
        for iteration in 0..=5 {
            for (case, width) in [
                ("add", 1),
                ("delete", 1),
                ("modify", 1),
                ("modify", 10),
                ("modify", 100),
                ("modify", 1000),
                ("noop", 0),
            ] {
                let start = if case == "add" { n } else { 0 };
                let keys: Vec<_> = (start..start + width.max(1)).map(key).collect();
                for i in start..start + width {
                    if case == "delete" {
                        w.remove(&key(i)).unwrap();
                    } else {
                        w.upsert(key(i), entry(i, if case == "add" { 1 } else { 2 }))
                            .unwrap();
                    }
                }
                let begin = Instant::now();
                let mut actual = 0;
                for p in &keys {
                    let wanted = rib.ordered().with_entry(p, |e| e.cloned()).unwrap();
                    let current = fib.ordered().with_entry(p, |c| c.cloned()).unwrap();
                    actual += u32::from(
                        black_box(operation(wanted.as_ref(), current.as_ref())).is_some(),
                    );
                }
                let ns = begin.elapsed().as_nanos();
                assert_eq!(actual, width);
                println!("MEM,{n},{iteration},{case},{width},{actual},{ns}");
                w.remove(&key(n)).unwrap();
                for i in 0..width {
                    w.upsert(key(i), entry(i, 1)).unwrap();
                }
            }
        }
    }
}
