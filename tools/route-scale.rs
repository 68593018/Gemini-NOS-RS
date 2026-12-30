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
    tokio::time::timeout(Duration::from_secs(15), async {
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
    let elapsed = start.elapsed().as_micros();
    let r = q.report();
    assert_eq!(r.changes - previous, delta as u64);
    assert_eq!(q.all().unwrap().len(), expected);
    println!(
        "{label} us={elapsed} changes={delta} size={expected} rib_version={}",
        r.rib_version
    );
    sample();
}
async fn scale(count: usize, direct: usize, extended: bool) {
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
    let (w, r) = share_table(Table::<RibTable>::new());
    let (m, q) = Manager::new(
        t.subscribe(256.try_into().unwrap()).unwrap(),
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
    let mut tx = c.begin();
    let key = rows.0[0].destination;
    tx.edit(&table_config, rows.0[0], None).unwrap();
    rows.0[0].gateway = "192.0.2.3".parse().unwrap();
    tx.edit(&table_config, rows.0[0], Some(())).unwrap();
    let t = Instant::now();
    c.commit(&mut tx).unwrap();
    confirm(
        &q,
        (2, 1),
        t,
        count + direct,
        (count + direct) as u64,
        1,
        "commit",
    )
    .await;
    assert_eq!(
        q.get(key).unwrap().unwrap().next_hop.gateway,
        Some("192.0.2.3".parse().unwrap())
    );
    let mut version = 2;
    if extended {
        for (delta, label, last) in [
            (count / 100, "pct1", 4),
            (count / 10, "pct10", 5),
            (count, "full", 6),
        ] {
            let mut tx = c.begin();
            for (i, route) in rows.0.iter_mut().take(delta).enumerate() {
                tx.edit(&table_config, *route, None).unwrap();
                route.gateway = std::net::Ipv4Addr::new(192, 0, 2, last + (i % 2) as u8 * 10);
                tx.edit(&table_config, *route, Some(())).unwrap();
            }
            let before = q.report().changes;
            let t = Instant::now();
            c.commit(&mut tx).unwrap();
            version += 1;
            confirm(&q, (version, 1), t, count + direct, before, delta, label).await;
        }
    }
    for (admin, iv, n, label) in [
        (Admin::Down, 2, 0, "withdraw"),
        (Admin::Up, 3, count + direct, "restore"),
    ] {
        let before = q.report().changes;
        row.admin = admin;
        let t = Instant::now();
        writer.upsert(row.name.clone(), row.clone()).unwrap();
        confirm(&q, (version, iv), t, n, before, count + direct, label).await;
    }
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert!(q.all().unwrap().is_empty());
    sample();
}
fn main() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            if let Ok(n) = std::env::var("T15_STATIC") {
                let d = std::env::var("T15_DIRECT").unwrap();
                scale(n.parse().unwrap(), d.parse().unwrap(), true).await;
            } else {
                for n in [100, 1000, 10000] {
                    scale(n, 1, false).await;
                }
            }
            println!("PASS V39");
        });
}
