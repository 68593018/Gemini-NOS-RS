//! RS-T11 integration composition only.
use nos_interface as iface;
use nos_model_interface::*;
use nos_model_route::*;
use nos_platform::{
    config::{Config, Validate},
    data::{self, SubscriptionUpdate as Update, Table, share_table},
    linux::{Events, Linux},
};
use nos_route::{self as route, Decision, Reason, Sync};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    process::Command,
    time::{Duration, Instant},
};
use tokio::{
    sync::{oneshot, watch},
    task::JoinHandle,
    time::{sleep, timeout},
};

const DEV: &str = "veth_nos";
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
type Center = Config<Product>;
fn prefix(ip: &str, len: u8) -> Prefix {
    Prefix::new(ip.parse().unwrap(), len).unwrap()
}
fn addr(ip: &str) -> Address {
    Address {
        ip: ip.parse().unwrap(),
        length: 24,
    }
}
fn static_route() -> StaticRoute {
    StaticRoute {
        destination: prefix("198.51.100.0", 24),
        gateway: "192.0.2.2".parse().unwrap(),
    }
}
fn product() -> Product {
    Product {
        interfaces: Interfaces(
            [(
                DEV.into(),
                Settings {
                    admin: Some(Admin::Up),
                    mtu: None,
                    addresses: vec![addr("192.0.2.1")],
                },
            )]
            .into(),
        ),
        routes: Routes(vec![static_route()]),
    }
}
fn edit(c: &Center, f: impl FnOnce(&mut Product)) -> u64 {
    let mut tx = c.begin();
    f(tx.edit());
    c.commit(tx).unwrap().version()
}
fn ip(args: &str) -> String {
    let out = Command::new("ip")
        .args(args.split_whitespace())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args}: {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
async fn wait(f: impl Fn() -> bool) {
    timeout(Duration::from_secs(6), async {
        while !f() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap()
}
struct Task<E> {
    stop: oneshot::Sender<()>,
    join: JoinHandle<Result<(), E>>,
}
impl<E: std::fmt::Debug> Task<E> {
    async fn stop(self) {
        self.stop.send(()).unwrap();
        timeout(Duration::from_secs(3), self.join)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    }
}
struct Interface {
    q: iface::Query,
    input: route::Input,
    task: Task<iface::Error>,
}
impl Interface {
    fn start(c: &Center) -> Self {
        let (w, table) = share_table(Table::<InterfaceTable>::new());
        let (m, q) = iface::Manager::projected(
            c.subscribe(),
            |p| &p.interfaces,
            w,
            table.clone(),
            || Ok((Linux::connect()?, Events::subscribe()?)),
        )
        .unwrap();
        let input = route::Input {
            table,
            status: q.subscribe(),
        };
        let (stop, rx) = oneshot::channel();
        Self {
            q,
            input,
            task: Task {
                stop,
                join: tokio::spawn(m.run(rx)),
            },
        }
    }
}
type Sub = data::Subscription<RibTable>;
struct Router {
    q: route::Query,
    fast: Sub,
    slow: Sub,
    task: Task<route::Error>,
    binding: watch::Sender<route::Input>,
}
impl Router {
    fn start(c: &Center, input: route::Input) -> Self {
        let (w, r) = share_table(Table::<RibTable>::new());
        let fast = r.subscribe(32.try_into().unwrap()).unwrap();
        let slow = r.subscribe(1.try_into().unwrap()).unwrap();
        let (binding, inputs) = watch::channel(input);
        let (m, q) = route::Manager::new(
            c.subscribe(),
            |p| &p.routes,
            inputs,
            1.try_into().unwrap(),
            w,
            r,
        )
        .unwrap();
        let (stop, rx) = oneshot::channel();
        Self {
            q,
            fast,
            slow,
            binding,
            task: Task {
                stop,
                join: tokio::spawn(m.run(rx)),
            },
        }
    }
    async fn ready(&self, v: u64, count: usize) {
        wait(|| {
            let report = self.q.report();
            report.sync == Sync::Ready
                && report.config_version == Some(v)
                && self.q.all().unwrap().len() == count
        })
        .await;
    }
    async fn stop(self) {
        self.task.stop().await;
        assert_eq!(self.q.report().sync, Sync::Stopped);
        assert!(self.q.all().unwrap().is_empty());
    }
}
async fn changes(s: &mut Sub) -> Update<Prefix> {
    timeout(Duration::from_secs(2), s.next())
        .await
        .unwrap()
        .unwrap()
}
fn snapshot(s: &mut Sub) -> Vec<Entry> {
    let mut rows = vec![];
    s.resync(|_, e| rows.push(e.clone())).unwrap();
    rows.sort_by_key(|e| e.destination);
    rows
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
fn check_kernel() {
    let routes = ip("-4 route show table all");
    assert!(
        routes.lines().all(|l| l.contains("proto kernel")),
        "{routes}"
    );
    assert!(!routes.contains("198.51.100."));
}
async fn stress() {
    let c = Center::new(product()).unwrap();
    let before = resources();
    for _ in 0..50 {
        let i = Interface::start(&c);
        let r = Router::start(&c, i.input.clone());
        r.ready(0, 2).await;
        r.stop().await;
        i.task.stop().await;
    }
    assert_eq!(before, resources());
    println!("50 interface + route restarts OK");
    let i = Interface::start(&c);
    let mut r = Router::start(&c, i.input.clone());
    r.ready(0, 2).await;
    let base = c.snapshot();
    let mut rounds = 0;
    let start = Instant::now();
    let mut notices = 0;
    let mut recovered = 0;
    while start.elapsed() < Duration::from_secs(300) {
        if rounds != 0 && rounds % 500 == 0 {
            r.stop().await;
            r = Router::start(&c, i.input.clone());
            r.ready(c.snapshot().version(), 2).await;
        }
        snapshot(&mut r.fast);
        snapshot(&mut r.slow);
        let v = edit(&c, |p| {
            p.interfaces.0.get_mut(DEV).unwrap().admin = Some(Admin::Down)
        });
        r.ready(v, 0).await;
        assert_eq!(
            r.q.statics()[&static_route()],
            Decision::Unresolved(Reason::Unreachable)
        );
        assert!(matches!(changes(&mut r.fast).await,Update::Changes{keys,..} if keys.len()==2));
        notices += 1;
        let v = edit(&c, |p| {
            p.interfaces.0.get_mut(DEV).unwrap().admin = Some(Admin::Up);
            p.routes.0.clear()
        });
        r.ready(v, 1).await;
        assert!(r.q.statics().is_empty());
        assert!(matches!(changes(&mut r.fast).await, Update::Changes { .. }));
        notices += 1;
        let v = c.rollback(&base).unwrap().version();
        r.ready(v, 2).await;
        assert!(matches!(
            r.q.statics()[&static_route()],
            Decision::Selected(_)
        ));
        assert!(matches!(changes(&mut r.fast).await, Update::Changes { .. }));
        notices += 1;
        assert!(matches!(changes(&mut r.slow).await, Update::ResyncRequired));
        assert_eq!(snapshot(&mut r.slow), r.q.all().unwrap());
        recovered += 1;
        rounds += 1;
        if rounds % 250 == 0 {
            println!("{rounds} {:?} {:?}", start.elapsed(), r.q.report());
            resources();
            check_kernel();
        }
        sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(c.snapshot().value(), &product());
    assert_eq!(i.q.report().recoveries, 0);
    assert_eq!(i.q.get(DEV).unwrap().unwrap().admin, Admin::Up);
    assert_eq!(
        r.q.get(static_route().destination)
            .unwrap()
            .unwrap()
            .next_hop
            .interface,
        DEV
    );
    check_kernel();
    println!(
        "elapsed={:?} rounds={rounds} commits={} notices={notices} slow_resync={recovered} interface_losses=0 final={:?}",
        start.elapsed(),
        rounds * 3,
        r.q.all().unwrap()
    );
    r.stop().await;
    i.task.stop().await;
    assert_eq!(resources(), before);
    println!("PASS V38")
}
fn main() {
    assert_eq!(
        fs::read_link("/proc/self/ns/net").unwrap().to_str(),
        Some(std::env::var("T11_NETNS").unwrap().as_str())
    );
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            if std::env::args().nth(1).as_deref() == Some("stress") {
                stress().await
            } else {
                functional().await
            }
        });
}
fn overflow() {
    use std::{io::Write, process::Stdio};
    let mut process = Command::new("ip")
        .args(["-batch", "-"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = process.stdin.take().unwrap();
    for i in 0..2048 {
        writeln!(input, "link set lo mtu {}", 65535 + i % 2).unwrap();
    }
    drop(input);
    assert!(process.wait().unwrap().success());
}

async fn signals() {
    let c = Center::new(product()).unwrap();
    let (mut w, table) = share_table(Table::<InterfaceTable>::new());
    let (status, rx) = watch::channel(iface::Report::default());
    let r = Router::start(&c, route::Input { table, status: rx });
    wait(|| r.q.report().sync == Sync::Waiting(iface::SyncState::Starting)).await;
    assert_eq!(r.q.statics()[&static_route()], Decision::Configured);
    status.send_modify(|s| s.sync = iface::SyncState::Ready);
    r.ready(0, 0).await;
    status.send_modify(|s| s.sync = iface::SyncState::Lost("injected".into()));
    wait(|| matches!(r.q.report().sync, Sync::Waiting(iface::SyncState::Lost(_)))).await;
    let row = State {
        name: "test".into(),
        index: 11,
        admin: Admin::Up,
        oper: Oper::Unknown,
        mtu: 1500,
        mac: None,
        addresses: [addr("192.0.2.1")].into(),
    };
    w.upsert(row.name.clone(), row.clone()).unwrap();
    tokio::task::yield_now().await;
    assert!(r.q.all().unwrap().is_empty());
    status.send_modify(|s| s.sync = iface::SyncState::Ready);
    r.ready(0, 2).await;
    let old = r.q.report().rib_version;
    w.upsert(row.name.clone(), row.clone()).unwrap();
    w.upsert(
        "other".into(),
        State {
            name: "other".into(),
            index: 12,
            admin: Admin::Down,
            ..row.clone()
        },
    )
    .unwrap();
    wait(|| r.q.report().resyncs == 1).await;
    assert_eq!(r.q.report().rib_version, old);
    // Two watch changes in the same executor turn coalesce. The epoch still
    // forces withdrawal and a fresh calculation from the unchanged table.
    status.send_modify(|s| {
        s.recoveries += 1;
        s.sync = iface::SyncState::Lost("coalesced".into());
    });
    status.send_modify(|s| s.sync = iface::SyncState::Ready);
    wait(|| r.q.report().rib_version == old + 4).await;
    assert_eq!(r.q.all().unwrap().len(), 2);
    status.send_modify(|s| s.sync = iface::SyncState::Stopped);
    wait(|| {
        r.q.report().sync == Sync::Waiting(iface::SyncState::Stopped)
            && r.q.all().unwrap().is_empty()
    })
    .await;
    r.stop().await;
    println!(
        "PASS V10 V11 V14 V28 controlled empty/nonempty status ordering, duplicate keys and Interface overflow"
    );
}

async fn functional() {
    signals().await;
    let c = Center::new(Product::default()).unwrap();
    let mut cancelled = c.begin();
    *cancelled.edit() = product();
    drop(cancelled);
    for bad_iface in [true, false] {
        let mut tx = c.begin();
        *tx.edit() = product();
        if bad_iface {
            tx.edit().interfaces.0.get_mut(DEV).unwrap().mtu = Some(1)
        } else {
            tx.edit().routes.0[0].gateway = "224.0.0.1".parse().unwrap()
        }
        assert!(c.commit(tx).is_err());
        assert_eq!(c.snapshot().version(), 0);
        assert_eq!(c.snapshot().value(), &Product::default());
    }
    println!("PASS V6 cancelled candidate and both validation failures");
    let i = Interface::start(&c);
    let mut r = Router::start(&c, i.input.clone());
    r.ready(0, 0).await;
    assert!(ip("-4 addr show veth_nos").is_empty());
    for sub in [&mut r.fast, &mut r.slow] {
        assert!(matches!(changes(sub).await, Update::ResyncRequired));
        assert!(snapshot(sub).is_empty());
    }
    let v = edit(&c, |p| *p = product());
    r.ready(v, 2).await;
    let good = c.snapshot();
    let direct = prefix("192.0.2.99", 24);
    let st = static_route();
    assert_eq!(r.q.get(direct).unwrap().unwrap().source, Source::Connected);
    let via = r.q.get(st.destination).unwrap().unwrap();
    assert_eq!(via.next_hop.gateway, Some(st.gateway));
    assert_eq!(via.next_hop.interface, DEV);
    assert_eq!(via.next_hop.index, i.q.get(DEV).unwrap().unwrap().index);
    assert_eq!(i.q.report().version, Some(v));
    assert!(
        matches!(changes(&mut r.fast).await,Update::Changes{keys,..} if keys.contains(&direct)&&keys.contains(&st.destination))
    );
    assert!(matches!(changes(&mut r.slow).await, Update::ResyncRequired));
    assert_eq!(snapshot(&mut r.slow), r.q.all().unwrap());
    println!(
        "PASS V5 V9 V15 V22 V29 V30 V31 unified v{v} {:?}",
        r.q.all().unwrap()
    );
    check_kernel();
    let path = std::path::PathBuf::from(std::env::var("T11_STARTUP").unwrap());
    c.save(&path).unwrap();
    let before = r.q.report();
    r.ready(edit(&c, |_| {}), 2).await;
    assert_eq!(before.rib_version, r.q.report().rib_version);
    assert_eq!(before.calculations, r.q.report().calculations);
    let writes = i.q.report().writes;
    ip("link set veth_nos mtu 1400");
    wait(|| i.q.get(DEV).unwrap().unwrap().mtu == 1400).await;
    let v = edit(&c, |p| p.routes.0[0].gateway = "192.0.2.3".parse().unwrap());
    r.ready(v, 2).await;
    wait(|| i.q.report().version == Some(v)).await;
    assert_eq!(i.q.report().writes, writes);
    assert_eq!(
        r.q.get(st.destination).unwrap().unwrap().next_hop.gateway,
        Some("192.0.2.3".parse().unwrap())
    );
    r.ready(edit(&c, |p| p.routes.0.clear()), 1).await;
    assert!(r.q.statics().is_empty());
    let def = StaticRoute {
        destination: prefix("0.0.0.0", 0),
        ..st
    };
    let host = StaticRoute {
        destination: prefix("10.1.2.3", 32),
        ..st
    };
    let same = StaticRoute {
        destination: direct,
        ..st
    };
    let alternate = StaticRoute {
        gateway: "192.0.2.3".parse().unwrap(),
        ..st
    };
    let missing = StaticRoute {
        gateway: "198.51.100.2".parse().unwrap(),
        ..host
    };
    r.ready(
        edit(&c, |p| {
            p.routes = Routes(vec![alternate, def, st, host, same, missing])
        }),
        4,
    )
    .await;
    assert!(matches!(r.q.statics()[&same], Decision::NotSelected(_)));
    assert!(matches!(
        r.q.statics()[&alternate],
        Decision::NotSelected(_)
    ));
    assert!(matches!(r.q.statics()[&st], Decision::Selected(_)));
    assert_eq!(
        r.q.statics()[&missing],
        Decision::Unresolved(Reason::Unreachable)
    );
    assert!(r.q.get(def.destination).unwrap().is_some());
    assert!(r.q.get(host.destination).unwrap().is_some());
    check_kernel();
    println!("PASS V8 V20 V21 V23 V25 V26 V32 {:?}", r.q.statics());
    r.ready(edit(&c, |p| p.routes.0.retain(|x| *x != st)), 4)
        .await;
    assert_eq!(
        r.q.get(st.destination).unwrap().unwrap().next_hop.gateway,
        Some(alternate.gateway)
    );
    r.ready(c.rollback(&good).unwrap().version(), 2).await;
    let v = edit(&c, |p| {
        p.interfaces
            .0
            .get_mut(DEV)
            .unwrap()
            .addresses
            .push(addr("192.0.2.4"))
    });
    wait(|| i.q.get(DEV).unwrap().unwrap().addresses.len() == 2).await;
    r.ready(v, 2).await;
    let v = edit(&c, |p| {
        p.interfaces.0.get_mut(DEV).unwrap().addresses.clear()
    });
    r.ready(v, 0).await;
    assert_eq!(
        r.q.statics()[&st],
        Decision::Unresolved(Reason::Unreachable)
    );
    r.ready(c.rollback(&good).unwrap().version(), 2).await;
    let v = edit(&c, |p| {
        p.interfaces.0.get_mut(DEV).unwrap().admin = Some(Admin::Down)
    });
    r.ready(v, 0).await;
    r.ready(c.rollback(&good).unwrap().version(), 2).await;
    println!("PASS V16 V17 V18 V24 V27");
    wait(|| r.q.report().interface_version == Some(i.input.table.version().unwrap())).await;
    let before = r.q.report().calculations;
    for n in 3..103 {
        edit(&c, |p| p.routes.0[0].gateway = [192, 0, 2, n].into());
    }
    r.ready(c.snapshot().version(), 2).await;
    assert_eq!(before + 1, r.q.report().calculations);
    assert_eq!(
        r.q.get(st.destination).unwrap().unwrap().next_hop.gateway,
        Some([192, 0, 2, 102].into())
    );
    r.ready(c.rollback(&good).unwrap().version(), 2).await;
    println!("PASS V33 100 commits coalesced");
    ip("link add extra index 77 type dummy");
    wait(|| i.q.get("extra").unwrap().is_some()).await;
    let other = prefix("203.0.113.1", 24);
    let v = edit(&c, |p| {
        p.interfaces.0.insert(
            "extra".into(),
            Settings {
                admin: Some(Admin::Up),
                mtu: None,
                addresses: vec![addr("203.0.113.1")],
            },
        );
    });
    r.ready(v, 3).await;
    ip("link set extra down");
    ip("link set extra name renamed");
    ip("link set renamed up");
    wait(|| {
        r.q.get(other)
            .unwrap()
            .is_some_and(|x| x.next_hop.interface == "renamed")
    })
    .await;
    ip("link del renamed");
    ip("link add fresh index 77 type dummy");
    wait(|| i.q.get("fresh").unwrap().is_some()).await;
    r.ready(v, 2).await;
    assert!(r.q.get(other).unwrap().is_none());
    ip("link del fresh");
    r.ready(c.rollback(&good).unwrap().version(), 2).await;
    println!("PASS V19 reused ifindex 77");
    overflow();
    wait(|| {
        matches!(r.q.report().sync, Sync::Waiting(iface::SyncState::Lost(_)))
            && r.q.all().unwrap().is_empty()
    })
    .await;
    println!("PASS V12 real overflow {:?}", r.q.report());
    let v = c.snapshot().version();
    r.ready(v, 2).await;
    assert!(i.q.report().recoveries > 0);
    println!("PASS V13");
    i.task.stop().await;
    wait(|| {
        r.q.report().sync == Sync::Waiting(iface::SyncState::Stopped)
            && r.q.all().unwrap().is_empty()
    })
    .await;
    let i = Interface::start(&c);
    r.binding.send_replace(i.input.clone());
    r.ready(v, 2).await;
    println!("PASS V34 rebind");
    edit(&c, |p| p.routes.0.clear());
    r.stop().await;
    let r = Router::start(&c, i.input.clone());
    r.ready(c.snapshot().version(), 1).await;
    r.stop().await;
    i.task.stop().await;
    println!("PASS V35 pending commit and restart");
    ip("link set veth_nos mtu 1500");
    ip("link set veth_nos down");
    let restored = Center::load(&path, None).unwrap();
    assert_eq!(restored.snapshot().value(), &product());
    let i = Interface::start(&restored);
    let r = Router::start(&restored, i.input.clone());
    r.ready(good.version(), 2).await;
    check_kernel();
    println!("PASS V7 restored {:?}", r.q.report());
    r.stop().await;
    i.task.stop().await;
}
