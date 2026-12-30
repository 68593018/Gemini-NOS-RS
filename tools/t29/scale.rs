//! Pure memory scale observation, no Linux Access or interface creation.
use nos_model_interface::status::{Report, SyncState};
use nos_model_interface::*;
use nos_model_route::*;
use nos_platform::{
    config::tables::ConfigTables,
    data::{Table, share_table},
};
use nos_route::{Input, Manager, Query, Sync};
use std::{
    fs,
    time::{Duration, Instant},
};
use tokio::sync::{oneshot, watch};

fn sample() {
    println!(
        "{}",
        fs::read_to_string("/proc/self/smaps_rollup")
            .unwrap()
            .lines()
            .find(|l| l.starts_with("Pss:"))
            .unwrap()
    );
    let stat = fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<_> = stat.split_whitespace().collect();
    println!(
        "user_ticks={} system_ticks={} tasks={} {}",
        fields[13],
        fields[14],
        tokio::runtime::Handle::current()
            .metrics()
            .num_alive_tasks(),
        fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .filter(|s| s.starts_with("VmRSS") || s.starts_with("Threads"))
            .collect::<Vec<_>>()
            .join(" ")
    );
}
async fn confirm(
    q: &Query,
    versions: (u64, u64),
    start: Instant,
    expected: usize,
    previous: u64,
    delta: usize,
    label: &str,
) {
    let (v, iv) = versions;
    tokio::time::timeout(Duration::from_secs(180), async {
        loop {
            let r = q.report();
            if r.sync == Sync::Ready
                && r.config_version == Some(v)
                && r.interface_version == Some(iv)
            {
                break;
            }
            tokio::task::yield_now().await
        }
    })
    .await
    .unwrap();
    let elapsed = start.elapsed().as_nanos();
    let r = q.report();
    assert_eq!(r.changes - previous, delta as u64);
    assert_eq!(q.reader().ordered().version().unwrap(), r.rib_version);
    println!(
        "{label} ns={elapsed} changes={delta} size={expected} rib_version={}",
        r.rib_version
    );
    sample();
}
async fn scale(count: usize, direct: usize) {
    println!("memory static_routes={count} direct={direct}");
    let mut rows = Routes(
        (0..count)
            .map(|n| StaticRoute {
                destination: Prefix::new((0x0a000000 + n as u32).into(), 32).unwrap(),
                gateway: "192.0.2.2".parse().unwrap(),
            })
            .collect(),
    );
    let mut b = ConfigTables::default();
    let reg = nos_route::register_config(&mut b).unwrap();
    let c = b.freeze().unwrap();
    let t = c.table(&reg).unwrap();
    let mut init = c.begin();
    for &r in &rows.0 {
        init.edit(&t, r, Some(())).unwrap();
    }
    c.commit(&mut init).unwrap();
    let (mut writer, table) = share_table(Table::<InterfaceTable>::new());
    let mut row = State {
        name: "sim0".into(),
        index: 3,
        admin: Admin::Up,
        oper: Oper::Up,
        mtu: 1500,
        mac: None,
        addresses: [Address {
            ip: "192.0.2.1".parse().unwrap(),
            length: 24,
        }]
        .into(),
    };
    for i in 1..direct {
        row.addresses.insert(Address {
            ip: (0xac100001 + (i as u32) * 256).into(),
            length: 24,
        });
    }
    writer.upsert(row.name.clone(), row.clone()).unwrap();
    let (_tx, status) = watch::channel(Report {
        sync: SyncState::Ready,
        ..Default::default()
    });
    let (_bind, inputs) = watch::channel(Input { table, status });
    let (w, r) = nos_route::create_rib();
    let (m, q) = Manager::new(
        t.subscribe(2048.try_into().unwrap()).unwrap(),
        inputs,
        4.try_into().unwrap(),
        w,
        r,
    )
    .unwrap();
    let (stop, rx) = oneshot::channel();
    sample();
    let table_config = t;
    let t = Instant::now();
    let task = tokio::spawn(m.run(rx));
    confirm(&q, (1, 1), t, count + direct, 0, count + direct, "build").await;
    use std::sync::{
        Arc, Barrier,
        atomic::{AtomicBool, Ordering},
    };
    let mut version = 1;
    for (label, n) in [
        ("delete", 1),
        ("add", 1),
        ("modify", 1),
        ("batch10", 10),
        ("batch100", 100),
        ("batch1000", 1000),
        ("mixed", 1),
        ("resync", 2049),
    ] {
        let mut tx = c.begin();
        if label == "resync" {
            for i in 0..n {
                tx.edit(
                    &table_config,
                    StaticRoute {
                        destination: Prefix::new((0x0b000000 + i as u32).into(), 32).unwrap(),
                        gateway: "203.0.113.2".parse().unwrap(),
                    },
                    Some(()),
                )
                .unwrap();
            }
        } else {
            for route in rows.0.iter_mut().take(n) {
                if label != "add" {
                    tx.edit(&table_config, *route, None).unwrap();
                }
                if label != "delete" {
                    route.gateway = if route.gateway.octets()[3] == 2 {
                        "192.0.2.3"
                    } else {
                        "192.0.2.2"
                    }
                    .parse()
                    .unwrap();
                    tx.edit(&table_config, *route, Some(())).unwrap();
                }
            }
        }
        let mut readers = Vec::new();
        let gate = Arc::new(Barrier::new(5));
        let done = Arc::new(AtomicBool::new(false));
        if label == "mixed" {
            for _ in 0..4 {
                let (q, gate, done, k) =
                    (q.clone(), gate.clone(), done.clone(), rows.0[0].destination);
                readers.push(std::thread::spawn(move || {
                    let mut reads = 0;
                    assert!(q.get(k).unwrap().is_some());
                    gate.wait();
                    while !done.load(Ordering::Relaxed) {
                        assert!(q.get(k).unwrap().is_some());
                        reads += 1;
                        if reads % 64 == 0 {
                            std::thread::sleep(Duration::from_micros(50));
                        }
                    }
                    reads
                }));
            }
            gate.wait();
        }
        let before = q.report().changes;
        let t = Instant::now();
        eprintln!("ORIGIN {}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        c.commit(&mut tx).unwrap();
        eprintln!("T28 commit {}", t.elapsed().as_nanos());
        version += 1;
        confirm(
            &q,
            (version, 1),
            t,
            count + 1 - usize::from(label == "delete"),
            before,
            if label == "resync" { 0 } else { n },
            label,
        )
        .await;
        done.store(true, Ordering::Relaxed);
        for j in readers {
            println!("reader {}", j.join().unwrap());
        }
        assert_eq!(
            q.get(rows.0[0].destination)
                .unwrap()
                .map(|e| e.next_hop.gateway.unwrap()),
            (label != "delete").then_some(rows.0[0].gateway)
        );
    }
    for (iv, label) in [(2, "down"), (3, "up"), (4, "lost"), (5, "reachable")] {
        row.admin = if iv == 2 { Admin::Down } else { Admin::Up };
        row.addresses = [Address {
            ip: if iv == 4 { "192.0.3.1" } else { "192.0.2.1" }
                .parse()
                .unwrap(),
            length: 24,
        }]
        .into();
        let before = q.report().changes;
        let t = Instant::now();
        eprintln!("ORIGIN {}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        writer.upsert(row.name.clone(), row.clone()).unwrap();
        confirm(
            &q,
            (version, iv),
            t,
            match iv {
                2 => 0,
                4 => 1,
                _ => count + 1,
            },
            before,
            count + if iv < 4 { 1 } else { 2 },
            label,
        )
        .await;
    }
    assert_eq!(q.all().unwrap().len(), count + 1);
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert!(q.all().unwrap().is_empty());
    println!("PASS scale {count}");
}
fn main() {
    let n = std::env::args().nth(1).unwrap().parse().unwrap();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(scale(n, 1));
}
