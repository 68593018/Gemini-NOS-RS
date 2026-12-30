//! Compiled unchanged against the RS-T26 and RS-T27 archives.
use nos_model_interface::Settings;
use nos_model_route::Prefix;
use nos_platform::{config::tables::*, data::TableSpec};
use std::{collections::BTreeMap, hint::black_box, net::Ipv4Addr, time::Instant};
struct Ports;
impl TableSpec for Ports {
    type Key = String;
    type Entry = Settings;
    const NAME: &'static str = "interface.config";
}
struct Static;
impl TableSpec for Static {
    type Key = (Prefix, Ipv4Addr);
    type Entry = ();
    const NAME: &'static str = "route.static";
}
fn main() {
    for n in [1000, 10000, 100000, 1000000] {
        let mut b = ConfigTables::default();
        b.history_limits(HistoryLimits {
            records: 128,
            keys: 10000,
        });
        let reg = b
            .register::<Ports, _>(
                (0..n)
                    .map(|i| (format!("e{i}"), Settings::default()))
                    .collect::<BTreeMap<_, _>>(),
                |_, _| Ok(()),
            )
            .unwrap();
        b.register::<Static, _>(
            (0..n)
                .map(|i| {
                    (
                        (
                            Prefix::new(Ipv4Addr::from(0x0a000000u32 + i), 32).unwrap(),
                            Ipv4Addr::new(10, 0, 12, 2),
                        ),
                        (),
                    )
                })
                .collect::<BTreeMap<_, _>>(),
            |_, _| Ok(()),
        )
        .unwrap();
        let c = b.freeze().unwrap();
        let p = c.table(&reg).unwrap();
        let t = Instant::now();
        for _ in 0..10000 {
            black_box(c.begin());
        }
        let begin = t.elapsed().as_nanos() / 10000;
        let mut commit = Vec::new();
        let mut rollback = Vec::new();
        for step in 0..2000 {
            let mut tx = c.begin();
            tx.edit(
                &p,
                format!("e{}", step * 7919 % n),
                Some(Settings {
                    mtu: Some(1490),
                    ..Default::default()
                }),
            )
            .unwrap();
            let t = Instant::now();
            let changed = c.commit(&mut tx).unwrap();
            commit.push(t.elapsed().as_nanos());
            let t = Instant::now();
            let inverse = c.rollback(changed.version - 1).unwrap();
            rollback.push(t.elapsed().as_nanos());
            assert_eq!((changed.changed, inverse.changed), (1, 1));
        }
        commit.sort_unstable();
        rollback.sort_unstable();
        println!(
            "{n},{begin},{},{},{},{}",
            commit[1000], commit[1980], rollback[1000], rollback[1980]
        );
    }
}
