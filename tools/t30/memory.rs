// Test-only T29 reference. Time only the two operation-selection loops.
use super::*;
use nos_model_route::NextHop;
use std::{hint::black_box, time::Instant};

fn count(rib: &Rib, snapshot: &Snapshot, owned: &Owned, retained: &mut Owned) -> (usize, usize) {
    let mut deletes = 0;
    let mut adds = 0;
    for (p, (old, _)) in owned.clone() {
        if rib.get(&p).is_some_and(|e| {
            e.source == Source::Static && path(e) == old && !snapshot.foreign(&p, retained)
        }) {
            continue;
        }
        retained.remove(&p);
        deletes += 1;
    }
    for (p, e) in rib {
        if e.source == Source::Static
            && !retained.contains_key(p)
            && snapshot.active(e)
            && !snapshot.foreign(p, owned)
        {
            adds += 1;
        }
    }
    (deletes, adds)
}

#[test]
fn t30_memory() {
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
        let mut snapshot = Snapshot::default();
        snapshot.links.insert(
            1,
            linux::Link {
                index: 1,
                name: "dummy0".into(),
                admin_up: true,
                oper_state: Some(6),
                mtu: 1500,
                mac: None,
            },
        );
        let mut rib = Rib::new();
        let mut owned = Owned::new();
        for i in 0..n {
            let e = entry(i, 1);
            snapshot.rows.insert(key(i), vec![path(&e)]);
            owned.insert(key(i), (path(&e), "dummy0".into()));
            rib.insert(key(i), e);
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
                let expected = match case {
                    "add" => {
                        rib.insert(key(n), entry(n, 1));
                        (0, 1)
                    }
                    "delete" => {
                        rib.remove(&key(0));
                        (1, 0)
                    }
                    _ => {
                        for i in 0..width {
                            rib.insert(key(i), entry(i, 2));
                        }
                        (width as usize, width as usize)
                    }
                };
                let mut retained = owned.clone();
                let start = Instant::now();
                let actual = black_box(count(&rib, &snapshot, &owned, &mut retained));
                let ns = start.elapsed().as_nanos();
                assert_eq!(actual, expected);
                println!(
                    "MEM,{n},{iteration},{case},{width},{},{},{ns}",
                    actual.0, actual.1
                );
                rib.remove(&key(n));
                for i in 0..width {
                    rib.insert(key(i), entry(i, 1));
                }
            }
        }
    }
}
