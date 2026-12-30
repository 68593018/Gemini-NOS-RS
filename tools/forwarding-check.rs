//! One test process per isolated router namespace.
use nos_forwarding as fw;
use nos_interface as iface;
use nos_model_forwarding::FibTable;
use nos_model_interface::*;
use nos_model_route::*;
use nos_platform::{
    config::Validate,
    data::{SubscriptionUpdate, Table, share_table},
    linux::{self, Events, Linux},
};
use nos_route as route;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    net::Ipv4Addr,
    time::{Duration, Instant},
};
use tokio::{
    sync::{oneshot, watch},
    time::{sleep, timeout},
};
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Product {
    interfaces: Interfaces,
    routes: Routes,
}
impl Validate for Product {
    type Error = String;
    fn validate(&self) -> Result<(), String> {
        self.interfaces.validate()?;
        self.routes.validate()
    }
}
include!("t27/fixture.rs");
fn prefix(ip: &str, len: u8) -> Prefix {
    Prefix::new(ip.parse().unwrap(), len).unwrap()
}

fn resources() -> usize {
    let n = fs::read_dir("/proc/self/fd").unwrap().count();
    println!(
        "fd={n} tasks={} {}",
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
    n
}
fn product(node: &str) -> Product {
    let (ports, routes) = match node {
        "r1" => (
            [("lan", "192.168.1.1", 24), ("link12", "10.0.12.1", 30)],
            vec![("192.168.3.0", "10.0.12.2")],
        ),
        "r2" => (
            [("link21", "10.0.12.2", 30), ("link23", "10.0.23.1", 30)],
            vec![("192.168.1.0", "10.0.12.1"), ("192.168.3.0", "10.0.23.2")],
        ),
        "r3" => (
            [("link32", "10.0.23.2", 30), ("lan", "192.168.3.1", 24)],
            vec![("192.168.1.0", "10.0.23.1")],
        ),
        _ => panic!(),
    };
    Product {
        interfaces: Interfaces(
            ports
                .into_iter()
                .map(|(name, ip, length)| {
                    (
                        name.into(),
                        Settings {
                            admin: Some(Admin::Up),
                            mtu: None,
                            addresses: vec![Address {
                                ip: ip.parse().unwrap(),
                                length,
                            }],
                        },
                    )
                })
                .collect(),
        ),
        routes: Routes(
            routes
                .into_iter()
                .map(|(ip, g)| StaticRoute {
                    destination: prefix(ip, 24),
                    gateway: g.parse().unwrap(),
                })
                .collect(),
        ),
    }
}
fn main() {
    assert_eq!(
        fs::read_link("/proc/self/ns/net")
            .unwrap()
            .to_str()
            .unwrap(),
        std::env::var("TEST_NETNS").unwrap()
    );
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(run());
}
fn sockets() -> linux::Result<(Linux, Events)> {
    Ok((Linux::connect()?, Events::subscribe()?))
}
async fn run() {
    let node = std::env::args().nth(1).unwrap();
    let file = |s: &str| format!("{node}.{s}");
    linux::set_forwarding(true).unwrap();
    assert!(linux::forwarding().unwrap());
    let c = Center::new(product(&node));
    let good = c.version();
    let dest = product(&node).routes.0[0].destination;
    let baseline = resources();
    let (iw, it) = share_table(Table::<InterfaceTable>::new());
    let (im, iq) = iface::Manager::new(
        c.interfaces.subscribe(256.try_into().unwrap()).unwrap(),
        iw,
        it.clone(),
        sockets,
    )
    .unwrap();
    let (is, ir) = oneshot::channel();
    let ij = tokio::spawn(im.run(ir));
    let (ib, _) = watch::channel(route::Input {
        table: it.clone(),
        status: iq.subscribe(),
    });
    let start_route = || {
        let inputs = ib.subscribe();
        let (rw, rt) = share_table(Table::<RibTable>::new());
        let (rm, rq) = route::Manager::new(
            c.routes.subscribe(256.try_into().unwrap()).unwrap(),
            inputs,
            1.try_into().unwrap(),
            rw,
            rt.clone(),
        )
        .unwrap();
        let (rs, rr) = oneshot::channel();
        let rj = tokio::spawn(rm.run(rr));
        (rt, rq, rs, rj)
    };
    let (mut rt, mut rq, mut rs, mut rj) = start_route();
    let mut v = good;
    let mut quit = false;
    while !quit {
        let (rb, inputs) = watch::channel(fw::Input {
            table: rt.clone(),
            status: rq.subscribe(),
        });
        let (w, t) = share_table(Table::<FibTable>::new());
        let mut slow = t.subscribe(1.try_into().unwrap()).unwrap();
        slow.resync(|_, _| {}).unwrap();
        let mut fast = t.subscribe(64.try_into().unwrap()).unwrap();
        let (fm, q) = fw::Manager::new(inputs, 1.try_into().unwrap(), w, t, sockets).unwrap();
        let (stop, rx) = oneshot::channel();
        let join = tokio::spawn(fm.run(rx));
        loop {
            let Ok(cmd) = fs::read_to_string(file("cmd")) else {
                sleep(Duration::from_millis(3)).await;
                continue;
            };
            fs::remove_file(file("cmd")).unwrap();
            let mut status = rq.subscribe();
            status.snapshot();
            fast.resync(|_, _| {}).unwrap();
            let start = Instant::now();
            let args: Vec<_> = cmd.split_whitespace().collect();
            let action = args[0];
            let count: usize = args[1].parse().unwrap();
            match action {
                "stop" | "restart" => {
                    quit = action == "stop";
                    break;
                }
                "route-restart" => {
                    rs.send(()).unwrap();
                    rj.await.unwrap().unwrap();
                    timeout(Duration::from_secs(5), async {
                        while q.report().route != route::Sync::Stopped
                            || q.report().remaining != 0
                            || !q.all().unwrap().is_empty()
                        {
                            sleep(Duration::from_millis(1)).await;
                        }
                    })
                    .await
                    .unwrap();
                    (rt, rq, rs, rj) = start_route();
                    status = rq.subscribe();
                    rb.send_replace(fw::Input {
                        table: rt.clone(),
                        status: rq.subscribe(),
                    });
                }
                "delete" => v = edit(&c, |p| p.routes.0.clear()),
                "cut" | "heal" => {
                    let dev = if node == "r1" { "link12" } else { "link32" };
                    let index = iq.get(dev).unwrap().unwrap().index;
                    Linux::connect()
                        .unwrap()
                        .set_up(index, action == "heal")
                        .await
                        .unwrap();
                }
                "candidate" => {
                    v = edit(&c, |p| {
                        p.routes.0.push(StaticRoute {
                            destination: dest,
                            gateway: "10.0.12.2".parse().unwrap(),
                        })
                    })
                }
                "change" => {
                    v = edit(&c, |p| {
                        p.routes.0[0].gateway = "192.168.1.10".parse().unwrap()
                    })
                }
                "rollback" => v = c.center.rollback(good).unwrap().version,
                "burst" => {
                    for i in 0..50 {
                        v = edit(&c, |p| {
                            p.routes.0[0].gateway = if i % 2 == 0 {
                                "192.168.1.10"
                            } else {
                                "10.0.12.2"
                            }
                            .parse()
                            .unwrap()
                        });
                        tokio::task::yield_now().await;
                    }
                }
                "scale" => {
                    v = edit(&c, |p| {
                        p.routes = Routes(
                            (0..count - 2)
                                .map(|i| StaticRoute {
                                    destination: Prefix::new(
                                        Ipv4Addr::from(0xc6120000 + i as u32),
                                        32,
                                    )
                                    .unwrap(),
                                    gateway: "10.0.12.2".parse().unwrap(),
                                })
                                .collect(),
                        )
                    })
                }
                "single" => {
                    v = edit(&c, |p| {
                        p.routes.0[0].gateway = "192.168.1.10".parse().unwrap()
                    })
                }
                "special" => {
                    v = edit(&c, |p| {
                        for len in [0, 32] {
                            p.routes.0.push(StaticRoute {
                                destination: prefix("203.0.113.1", len),
                                gateway: "10.0.12.2".parse().unwrap(),
                            })
                        }
                    })
                }
                "slow" => {
                    assert!(matches!(
                        slow.next().await.unwrap(),
                        SubscriptionUpdate::ResyncRequired
                    ));
                    slow.resync(|_, _| {}).unwrap();
                }
                _ => {}
            }
            let mut rib_time = None;
            let result = timeout(Duration::from_secs(90), async {
                loop {
                    let r = rq.report();
                    if r.sync == route::Sync::Ready
                        && (r.config_version == Some(v)
                            || (iq.report().version == Some(v)
                                && r.interface_version == it.version().ok()))
                        && rt.len().unwrap() == count
                    {
                        rib_time.get_or_insert(start.elapsed());
                        let f = q.report();
                        if f.state == fw::State::Ready && f.version == Some(r.rib_version) {
                            if action == "conflict" {
                                if q.application(dest) == Some(fw::Application::Conflict)
                                    && q.get(dest).unwrap().is_none()
                                {
                                    break;
                                }
                            } else if q.differences().is_empty()
                                && q.all()
                                    .unwrap()
                                    .into_iter()
                                    .map(|c| c.path)
                                    .eq(rq.all().unwrap())
                            {
                                break;
                            }
                        }
                    }
                    tokio::select! {
                        _ = status.changed() => {}
                        update = fast.next() => {
                            if matches!(update.unwrap(),SubscriptionUpdate::ResyncRequired) {
                                fast.resync(|_,_|{}).unwrap();
                            }
                        }
                        _ = sleep(Duration::from_millis(2)) => {}
                    }
                }
            })
            .await;
            let elapsed = start.elapsed();
            if let Some(loss) = q.report().last_loss {
                println!("last_loss={loss}");
            }
            if result.is_err() {
                panic!("{cmd} {:?} {:?} {:?}", rq.report(), q.report(), iq.report())
            }
            let fib = q.all().unwrap();
            let mut l = Linux::connect().unwrap();
            let routes = l.routes(Some(254)).await.unwrap();
            for row in fib.iter().filter(|r| r.path.source == Source::Connected) {
                let path = &row.path;
                assert!(
                    routes
                        .iter()
                        .any(|r| r.destination.ip == path.destination.network()
                            && r.destination.length() == path.destination.length()
                            && r.protocol == row.protocol
                            && r.output == Some(path.next_hop.index)
                            && r.gateway == path.next_hop.gateway
                            && r.metric.unwrap_or_default() == row.metric)
                );
            }
            let actual: std::collections::BTreeSet<_> = routes
                .iter()
                .filter(|r| r.protocol == fw::PROTOCOL && r.metric == Some(4242))
                .map(|r| {
                    (
                        r.destination.ip,
                        r.destination.length(),
                        r.gateway,
                        r.output,
                    )
                })
                .collect();
            let expected: std::collections::BTreeSet<_> = fib
                .iter()
                .filter(|e| e.path.source == Source::Static)
                .map(|e| {
                    (
                        e.path.destination.network(),
                        e.path.destination.length(),
                        e.path.next_hop.gateway,
                        Some(e.path.next_hop.index),
                    )
                })
                .collect();
            assert_eq!(actual, expected);
            drop(l);
            println!(
                "{node} {cmd} rib_us={} total_us={} fib={} linux_static={} diff={} {:?} cpu_ticks={:?}",
                rib_time.unwrap().as_micros(),
                elapsed.as_micros(),
                fib.len(),
                actual.len(),
                q.differences().len(),
                q.report().stats,
                fs::read_to_string("/proc/self/stat")
                    .unwrap()
                    .split_whitespace()
                    .skip(13)
                    .take(2)
                    .collect::<Vec<_>>()
            );
            if count <= 6 && std::env::var_os("QUIET").is_none() {
                println!(
                    "RIB {:?} FIB {:?} diff {:?}",
                    rq.all().unwrap(),
                    fib,
                    q.differences()
                )
            }
            resources();
            fs::write(file("ok"), "ok").unwrap();
        }
        stop.send(()).unwrap();
        join.await.unwrap().unwrap();
        assert_eq!(q.report().state, fw::State::Stopped);
        assert!(q.all().unwrap().is_empty());
        println!("stopped {:?}", q.report().stats);
        if !quit {
            fs::write(file("ok"), "ok").unwrap();
        }
    }
    rs.send(()).unwrap();
    rj.await.unwrap().unwrap();
    is.send(()).unwrap();
    ij.await.unwrap().unwrap();
    sleep(Duration::from_millis(10)).await;
    assert_eq!(baseline, resources());
    assert_eq!(
        tokio::runtime::Handle::current()
            .metrics()
            .num_alive_tasks(),
        0
    );
}
