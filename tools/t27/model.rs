//! Release real-model comparison. One process per size to isolate peak RSS.
use nos_management::Configuration;
use nos_model_interface::Settings;
use nos_model_route::{Prefix, StaticRoute};
use nos_platform::{config::tables::*, data::SubscriptionUpdate};
use std::{env, fs, net::Ipv4Addr, sync::Barrier, time::Instant};

fn route(i: u32) -> StaticRoute {
    StaticRoute {
        destination: Prefix::new(Ipv4Addr::from(0x0a000000u32 + i), 32).unwrap(),
        gateway: Ipv4Addr::new(10, 0, 12, 2),
    }
}
fn memory(label: &str) {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let rollup = fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    let field = |key: &str| -> u64 {
        status
            .lines()
            .chain(rollup.lines())
            .find(|l| l.starts_with(key))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    };
    println!(
        "MEM,{label},{},{},{}",
        field("VmRSS:"),
        field("Pss:"),
        field("VmHWM:")
    );
}
fn main() {
    let n: u32 = env::args().nth(1).unwrap().parse().unwrap();
    let path = env::temp_dir().join(format!("model27-{}", std::process::id()));
    let limits = HistoryLimits {
        records: 128,
        keys: 10000,
    };
    let cfg = Configuration::open(&path, limits).unwrap();
    let c = &cfg.center;
    let ports = &cfg.interfaces;
    let routes = &cfg.routes;
    for base in (0..n).step_by(20000) {
        let mut tx = c.begin();
        for i in base..n.min(base + 20000) {
            tx.edit(ports, format!("e{i}"), Some(Settings::default()))
                .unwrap();
            tx.edit(routes, route(i), Some(())).unwrap();
        }
        c.commit(&mut tx).unwrap();
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut sub = ports.subscribe(2048.try_into().unwrap()).unwrap();
    let mut seen = 0;
    sub.resync(|_, _| {
        seen += 1;
        Ok(())
    })
    .unwrap();
    assert_eq!(seen, n);
    let mtu = |v| {
        Some(Settings {
            mtu: Some(v),
            ..Default::default()
        })
    };
    for r in 0..4 {
        let record = |op: &str, k: usize, t: Instant| {
            println!("TIME,{n},{r},{op},{k},{}", t.elapsed().as_nanos())
        };
        let t = Instant::now();
        for _ in 0..10000 {
            std::hint::black_box(c.begin());
        }
        record("begin10000", 1, t);
        for k in [1, 10, 100, 1000] {
            let mut tx = c.begin();
            let mut loser = c.begin();
            loser.edit(ports, "e0".into(), mtu(9000)).unwrap();
            let t = Instant::now();
            for i in 0..k {
                tx.edit(ports, format!("e{i}"), mtu(1400)).unwrap();
            }
            record("edit", k, t);
            let t = Instant::now();
            let first = c.commit(&mut tx).unwrap();
            record("commit", k, t);
            assert_eq!(first.changed, k);
            let t = Instant::now();
            let batch = rt.block_on(sub.next()).unwrap();
            record("consume", k, t);
            assert!(matches!(batch,SubscriptionUpdate::Changes{keys,..} if keys.len()==k));
            let t = Instant::now();
            assert!(matches!(
                c.commit(&mut loser),
                Err(ConfigError::Conflict(_))
            ));
            record("conflict", 1, t);
            let t = Instant::now();
            tx.edit(ports, "e0".into(), mtu(1401)).unwrap();
            tx.edit(routes, route(0), None).unwrap();
            record("delete_route_edit_port", 2, t);
            let t = Instant::now();
            assert_eq!(c.commit(&mut tx).unwrap().changed, 2);
            record("cross", 2, t);
            let t = Instant::now();
            assert_eq!(c.rollback(first.version - 1).unwrap().changed, k + 1);
            record("multi_rollback", k, t);
            assert!(
                matches!(rt.block_on(sub.next()).unwrap(),SubscriptionUpdate::Changes{keys,..} if keys.len()==k)
            );
            let t = Instant::now();
            tx.edit(routes, route(n), Some(())).unwrap();
            record("add_route", 1, t);
            let t = Instant::now();
            let v = c.commit(&mut tx).unwrap().version;
            record("route_commit", 1, t);
            let t = Instant::now();
            assert_eq!(c.rollback(v - 1).unwrap().changed, 1);
            record("single_rollback", 1, t);
        }
        let mut tx = c.begin();
        tx.edit(ports, "e0".into(), mtu(1500 + r)).unwrap();
        c.commit(&mut tx).unwrap();
        rt.block_on(sub.next()).unwrap();
        memory("before_save");
        let t = Instant::now();
        let (v, held) = c.save_timed(&path).unwrap();
        record("save", n as usize, t);
        println!("TIME,{n},{r},save_lock,{n},{}", held.as_nanos());
        memory("after_save");
        let t = Instant::now();
        let restored = Configuration::open(&path, limits).unwrap();
        record("startup", n as usize, t);
        assert_eq!(restored.version().unwrap(), v);
        assert_eq!(
            restored
                .interfaces
                .with_entry(&"e0".into(), |s| s.cloned())
                .unwrap(),
            mtu(1500 + r)
        );
        memory("after_load");
        drop(restored);
        let gate = Barrier::new(2);
        std::thread::scope(|scope| {
            let mut writer = c.begin();
            writer.edit(routes, route(n + 1 + r), Some(())).unwrap();
            let gate = &gate;
            let worker = scope.spawn(move || {
                gate.wait();
                std::thread::sleep(std::time::Duration::from_micros(100));
                let t = Instant::now();
                let w = c.commit(&mut writer).unwrap();
                record("save_writer", 1, t);
                w.version
            });
            gate.wait();
            c.save(&path).unwrap();
            c.rollback(worker.join().unwrap() - 1).unwrap();
        });
        let gate = Barrier::new(2);
        std::thread::scope(|scope| {
            let mut writer = c.begin();
            writer.edit(routes, route(n + 1 + r), Some(())).unwrap();
            let gate = &gate;
            let worker = scope.spawn(move || {
                gate.wait();
                let t = Instant::now();
                let w = c.commit(&mut writer).unwrap();
                record("resync_writer", 1, t);
                w.version
            });
            let mut first = true;
            let t = Instant::now();
            sub.resync(|_, _| {
                if first {
                    first = false;
                    gate.wait();
                }
                Ok(())
            })
            .unwrap();
            record("resync", n as usize, t);
            c.rollback(worker.join().unwrap() - 1).unwrap();
        });
    }
    fs::remove_file(&path).unwrap();
    for cap in [0, 4, 128] {
        let cfg = Configuration::open(
            &path,
            HistoryLimits {
                records: cap,
                keys: 10000,
            },
        )
        .unwrap();
        for r in 0..4 {
            let t = Instant::now();
            for i in 0..300 {
                let mut tx = cfg.center.begin();
                for j in 0..64 {
                    tx.edit(&cfg.interfaces, format!("e{j}"), mtu(1400 + i % 2))
                        .unwrap();
                }
                cfg.center.commit(&mut tx).unwrap();
            }
            let ns = t.elapsed().as_nanos();
            let h = cfg.center.with_running(|v| Ok(v.history())).unwrap();
            assert_eq!((h.records, h.keys), (cap, cap * 64));
            println!("TIME,{n},{r},history300,{cap},{ns}");
            memory("history");
        }
    }
}
