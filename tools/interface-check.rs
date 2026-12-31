use nos_interface::*;
use nos_model_interface::*;
use nos_platform::{
    config::tables::*,
    data::{self, SubscriptionUpdate as Update},
    linux::{self, Events, Linux},
};
use std::{
    fs,
    process::Command,
    time::{Duration, Instant},
};
use tokio::{
    sync::oneshot,
    task::JoinHandle,
    time::{sleep, timeout},
};

const NAME: &str = "veth_nos";
type Sub = data::Subscription<InterfaceTable>;
fn sockets() -> linux::Result<(Linux, Events)> {
    Ok((Linux::connect()?, Events::subscribe()?))
}
fn addr(ip: &str) -> Address {
    Address {
        ip: ip.parse().unwrap(),
        length: 24,
    }
}
fn base() -> Settings {
    Settings {
        admin: Some(Admin::Up),
        mtu: Some(1500),
        addresses: vec![addr("192.0.2.1")],
    }
}
fn ip(args: &str) -> String {
    let out = Command::new("ip")
        .args(args.split_whitespace())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args} {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
struct Rig {
    q: Query,
    fast: Sub,
    slow: Sub,
    stop: oneshot::Sender<()>,
    task: JoinHandle<Result<(), Error>>,
}
impl Rig {
    fn start(c: &Fixture) -> Self {
        let (w, r) = data::share_table(data::Table::<InterfaceTable>::new());
        let fast = r.subscribe(16.try_into().unwrap()).unwrap();
        let slow = r.subscribe(1.try_into().unwrap()).unwrap();
        let (manager, q) = Manager::new(
            c.t.subscribe(256.try_into().unwrap()).unwrap(),
            w,
            r,
            sockets,
        )
        .unwrap();
        let (stop, rx) = oneshot::channel();
        let task = tokio::spawn(manager.run(rx));
        Self {
            q,
            fast,
            slow,
            stop,
            task,
        }
    }
    async fn stop(self) {
        self.stop.send(()).unwrap();
        timeout(Duration::from_secs(2), self.task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(self.q.report().sync, SyncState::Stopped);
        assert!(self.q.all().unwrap().is_empty());
    }
    fn row(&self) -> State {
        self.q.get(NAME).unwrap().unwrap()
    }
    async fn wait(&self, condition: impl Fn() -> bool) {
        timeout(Duration::from_secs(6), async {
            while !condition() {
                sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("timeout {:?} {:?}", self.q.report(), self.q.all()));
    }
    async fn settled(&self, v: u64) -> Report {
        self.wait(|| {
            let r = self.q.report();
            r.sync == SyncState::Ready
                && r.version == Some(v)
                && !r.applications.values().any(|a| *a == Application::Pending)
        })
        .await;
        self.q.report()
    }
    async fn applied(&self, v: u64) {
        let r = self.settled(v).await;
        assert_eq!(
            r.applications.get(NAME),
            Some(&Application::Applied),
            "{r:?}"
        );
    }
}
struct Fixture {
    c: ConfigCenter,
    t: ConfigTable<InterfaceConfigTable>,
}
impl Fixture {
    fn open(path: Option<&std::path::Path>) -> Self {
        let mut b = ConfigTables::default();
        b.history_limits(HistoryLimits {
            records: 128,
            keys: 10000,
        });
        let i = register_config(&mut b).unwrap();
        let c = if let Some(p) = path {
            b.startup(p, |_| Ok(())).unwrap()
        } else {
            b.freeze().unwrap()
        };
        Self {
            t: c.table(&i).unwrap(),
            c,
        }
    }
    fn version(&self) -> u64 {
        self.c.with_running(|v| Ok(v.version())).unwrap()
    }
    fn get(&self, k: &str) -> Option<Settings> {
        self.t.with_entry(&k.to_owned(), |s| s.cloned()).unwrap()
    }
}
fn commit(c: &Fixture, s: Settings) -> u64 {
    let mut tx = c.c.begin();
    tx.edit(&c.t, NAME.into(), Some(s)).unwrap();
    c.c.commit(&mut tx).unwrap().version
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
async fn next(sub: &mut Sub) -> Update<String> {
    timeout(Duration::from_secs(3), sub.next())
        .await
        .unwrap()
        .unwrap()
}
async fn stress() {
    let c = Fixture::open(None);
    let before = resources();
    for _ in 0..50 {
        let r = Rig::start(&c);
        r.settled(0).await;
        r.stop().await;
    }
    assert_eq!(before, resources());
    println!("PASS V33 50 start/stop");
    let mut r = Rig::start(&c);
    r.settled(0).await;
    r.fast.resync(|_, _| {}).unwrap();
    r.slow.resync(|_, _| {}).unwrap();
    let start = Instant::now();
    let mut delays = Vec::new();
    let mut notices = 0;
    let mut rounds = 0;
    while rounds < 100 || start.elapsed() < Duration::from_secs(300) {
        for up in [false, true] {
            let setting = if up {
                base()
            } else {
                Settings {
                    admin: Some(Admin::Down),
                    mtu: Some(1420),
                    addresses: vec![],
                }
            };
            let t = Instant::now();
            let version = commit(&c, setting);
            r.applied(version).await;
            delays.push(t.elapsed().as_micros());
            assert!(
                matches!(next(&mut r.fast).await,Update::Changes{keys,..} if keys.contains(NAME))
            );
            notices += 1;
        }
        ip(if rounds % 2 == 0 {
            "link set lo mtu 65535"
        } else {
            "link set lo mtu 65536"
        });
        r.wait(|| {
            r.q.get("lo").unwrap().unwrap().mtu == if rounds % 2 == 0 { 65535 } else { 65536 }
        })
        .await;
        assert!(matches!(next(&mut r.fast).await,Update::Changes{keys,..} if keys.contains("lo")));
        notices += 1;
        rounds += 1;
        if rounds % 250 == 0 {
            println!("{rounds} {:?} {:?}", start.elapsed(), r.q.report());
            resources();
        }
        sleep(Duration::from_millis(100)).await;
    }
    assert!(matches!(next(&mut r.slow).await, Update::ResyncRequired));
    let mut snapshot = Vec::new();
    r.slow.resync(|_, row| snapshot.push(row.clone())).unwrap();
    snapshot.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(snapshot, r.q.all().unwrap());
    assert_eq!(r.row().addresses, [addr("192.0.2.1")].into());
    assert_eq!(r.row().mtu, 1500);
    assert_eq!(r.row().admin, Admin::Up);
    assert_eq!(c.get(NAME).unwrap(), base());
    let report = r.q.report();
    assert_eq!(report.recoveries, 0);
    delays.sort_unstable();
    let n = delays.len();
    println!(
        "elapsed={:?} rounds={rounds} commits={n} applied={n} failed=0 notifications={notices} subscriber_resync=1 {report:?}",
        start.elapsed()
    );
    println!(
        "confirmation_us P50={} P95={} P99={} max={}",
        delays[n / 2],
        delays[n * 95 / 100],
        delays[n * 99 / 100],
        delays[n - 1]
    );
    r.stop().await;
    assert_eq!(resources(), before);
    println!("PASS V34")
}
include!("t31/bench.rs");
fn main() {
    assert_eq!(
        fs::read_link("/proc/self/ns/net").unwrap().to_str(),
        Some(std::env::var("T10_NETNS").unwrap().as_str())
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        if let Ok(n) = std::env::var("T31_COUNT") {
            return bench(n.parse().unwrap()).await;
        }
        if std::env::args().nth(1).as_deref() == Some("stress") {
            stress().await
        } else {
            functional().await
        }
    });
}
fn manager(c: &Fixture, open: fn() -> linux::Result<(Linux, Events)>) -> (Manager, Query) {
    let (w, r) = data::share_table(data::Table::<InterfaceTable>::new());
    Manager::new(c.t.subscribe(256.try_into().unwrap()).unwrap(), w, r, open).unwrap()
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
async fn initial(c: &Fixture) {
    let (m, q) = manager(c, || {
        Err(linux::Error::Connection("injected open failure".into()))
    });
    let (_tx, rx) = oneshot::channel();
    assert!(matches!(m.run(rx).await, Err(Error::Linux(_))));
    assert_eq!(q.report().sync, SyncState::Stopped);
    for flood in [true, false] {
        let (m, q) = manager(c, sockets);
        let (tx, rx) = oneshot::channel();
        let mut run = Box::pin(m.run(rx));
        tokio::select! {biased; result=&mut run=>panic!("{result:?}"),_=std::future::ready(())=>{}}
        assert_eq!(q.report().sync, SyncState::Starting);
        if flood {
            overflow();
            let err = run.await.unwrap_err();
            println!("initial overflow {err:?}");
            assert!(matches!(err, Error::Linux(linux::Error::Resync(_))));
            assert_eq!(q.report().sync, SyncState::Stopped);
            continue;
        }
        ip("link add ephemeral type dummy");
        ip("link del ephemeral");
        ip("link add race index 77 type dummy");
        ip("link set race mtu 1301");
        ip("addr add 203.0.113.8/24 dev race");
        let task = tokio::spawn(run);
        timeout(Duration::from_secs(3), async {
            while q.report().sync != SyncState::Ready {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert!(q.get("ephemeral").unwrap().is_none());
        let race = q.get("race").unwrap().unwrap();
        assert_eq!(race.mtu, 1301);
        assert!(race.addresses.contains(&addr("203.0.113.8")));
        tx.send(()).unwrap();
        task.await.unwrap().unwrap();
    }
    println!("PASS V5 V7 real dump race and overflow, injected open failure");
}
async fn cancel(c: &Fixture) {
    // Poll exactly one manager step at a time. Drop after kernel mutation, before confirmation.
    let v = commit(
        c,
        Settings {
            mtu: Some(1477),
            ..Default::default()
        },
    );
    let (m, q) = manager(c, sockets);
    let (_tx, rx) = oneshot::channel();
    let mut run = Box::pin(m.run(rx));
    timeout(Duration::from_secs(3),async{
 loop{
 tokio::select!{biased; result=&mut run=>panic!("{result:?}"),_=std::future::ready(())=>{}}
 if ip("link show veth_nos").contains("mtu 1477"){break}
 tokio::task::yield_now().await;
 }
 }).await.unwrap();
    assert_eq!(q.report().applications[NAME], Application::Pending);
    drop(run);
    let r = Rig::start(c);
    r.applied(v).await;
    assert_eq!(r.row().mtu, 1477);
    assert_eq!(r.q.report().writes, 0);
    r.stop().await;
    println!(
        "PASS V28 controlled cancellation after real kernel write, fresh sockets and readback"
    );
}
async fn change(sub: &mut Sub, name: &str) {
    assert!(matches!(next(sub).await,Update::Changes{keys,..} if keys.contains(name)));
}
async fn functional() {
    let c = Fixture::open(None);
    initial(&c).await;
    cancel(&c).await;
    let mut r = Rig::start(&c);
    r.applied(c.version()).await;
    assert_eq!(r.q.all().unwrap().len(), 3);
    assert_eq!(r.row().admin, Admin::Down);
    assert!(r.row().addresses.is_empty());
    assert_eq!(r.row().mac.unwrap().len(), 6);
    assert_eq!(r.q.get("race").unwrap().unwrap().index, 77);
    for s in [&mut r.fast, &mut r.slow] {
        assert!(matches!(next(s).await, Update::ResyncRequired));
        let mut n = 0;
        s.resync(|_, _| n += 1).unwrap();
        assert_eq!(n, 3);
    }
    println!("PASS V3 V6 V31 initial states {:?}", r.q.all().unwrap());
    let mut tx = c.c.begin();
    tx.edit(&c.t, NAME.into(), Some(base())).unwrap();
    drop(tx);
    let old = c.version();
    let mut bad = c.c.begin();
    assert!(bad.edit(&c.t, "bad/name".into(), Some(base())).is_err());
    assert_eq!(c.version(), old);
    println!("PASS V13");
    let v = commit(&c, base());
    r.applied(v).await;
    assert!(ip("-4 addr show veth_nos").contains("192.0.2.1/24"));
    assert!(ip("link show veth_nos").contains("mtu 1500"));
    change(&mut r.fast, NAME).await;
    change(&mut r.slow, NAME).await;
    let good = c.version();
    let extra = addr("198.51.100.1");
    let mut two = base();
    two.addresses.push(extra);
    two.admin = Some(Admin::Down);
    two.mtu = Some(1410);
    r.applied(commit(&c, two.clone())).await;
    assert_eq!(r.row().admin, Admin::Down);
    assert_eq!(r.row().mtu, 1410);
    assert_eq!(r.row().addresses.len(), 2);
    change(&mut r.fast, NAME).await;
    let before = r.q.report();
    r.applied(commit(&c, two)).await;
    assert_eq!(before.writes, r.q.report().writes);
    assert_eq!(before.updates, r.q.report().updates);
    r.applied(c.c.rollback(good).unwrap().version).await;
    assert_eq!(r.row().admin, Admin::Up);
    assert!(!ip("-4 addr show veth_nos").contains("198.51.100.1"));
    change(&mut r.fast, NAME).await;
    println!("PASS V8 V9 V10 V11 V12 V16 V18 V29");
    let before = r.q.report().writes;
    for mtu in 1300..1400 {
        commit(
            &c,
            Settings {
                mtu: Some(mtu),
                ..base()
            },
        );
    }
    r.applied(c.version()).await;
    assert_eq!(r.row().mtu, 1399);
    assert_eq!(r.q.report().writes, before + 1);
    println!("PASS V17 100 commits one write");
    let mut failed = c.c.begin();
    failed
        .edit(&c.t, "not_present".into(), Some(base()))
        .unwrap();
    let v = c.c.commit(&mut failed).unwrap().version;
    let status = r.settled(v).await;
    assert!(matches!(
        status.applications["not_present"],
        Application::Failed(_)
    ));
    assert!(c.get("not_present").is_some());
    assert!(r.q.get("not_present").unwrap().is_none());
    r.applied(c.c.rollback(good).unwrap().version).await;
    // Force Linux's primary/secondary protection while another field succeeds.
    ip("addr add 192.0.2.9/24 dev veth_nos");
    r.wait(|| r.row().addresses.len() == 2).await;
    let partial = Settings {
        mtu: Some(1440),
        ..Default::default()
    };
    let status = r.settled(commit(&c, partial.clone())).await;
    println!("partial {status:?}");
    assert!(matches!(&status.applications[NAME],Application::Failed(s) if s.contains("secondary")));
    assert_eq!(r.row().mtu, 1440);
    assert_eq!(r.row().addresses.len(), 2);
    assert_eq!(c.get(NAME).unwrap(), partial);
    ip("addr del 192.0.2.9/24 dev veth_nos");
    r.wait(|| r.row().addresses.len() == 1).await;
    r.applied(commit(&c, base())).await;
    println!("PASS V14 V15 V25");
    ip("addr add 203.0.113.12/24 dev veth_nos");
    r.wait(|| r.row().addresses.len() == 2).await;
    let mut borrowed = base();
    borrowed.addresses.push(addr("203.0.113.12"));
    r.applied(commit(&c, borrowed)).await;
    r.applied(commit(&c, base())).await;
    assert!(ip("-4 addr show veth_nos").contains("203.0.113.12"));
    ip("addr del 203.0.113.12/24 dev veth_nos");
    r.wait(|| r.row().addresses.len() == 1).await;
    let writes = r.q.report().writes;
    ip("link set veth_nos down");
    ip("link set veth_nos mtu 1405");
    r.wait(|| r.row().admin == Admin::Down && r.row().mtu == 1405)
        .await;
    assert!(matches!(
        r.q.report().applications[NAME],
        Application::Failed(_)
    ));
    assert_eq!(r.q.report().writes, writes);
    // An identical edit no longer publishes a revision. Prove that it
    // stays silent, then explicitly reapply through a real edit and rollback.
    let target = c.version();
    assert_eq!(commit(&c, base()), target);
    assert_eq!(r.q.report().writes, writes);
    let mut retry = base();
    retry.mtu = Some(1499);
    r.applied(commit(&c, retry)).await;
    r.applied(c.c.rollback(target).unwrap().version).await;
    assert_eq!(r.row().admin, Admin::Up);
    assert_eq!(r.row().mtu, 1500);
    println!("PASS V20 V21 V24");
    ip("link set race name renamed");
    r.wait(|| r.q.get("renamed").unwrap().is_some() && r.q.get("race").unwrap().is_none())
        .await;
    while matches!(next(&mut r.fast).await,Update::Changes{keys,..} if !keys.contains("race")) {}
    ip("link del renamed");
    r.wait(|| r.q.get("renamed").unwrap().is_none()).await;
    change(&mut r.fast, "renamed").await;
    ip("link add newdev index 77 type dummy");
    r.wait(|| r.q.get("newdev").unwrap().is_some()).await;
    let new = r.q.get("newdev").unwrap().unwrap();
    assert_eq!(new.index, 77);
    assert!(new.addresses.is_empty());
    change(&mut r.fast, "newdev").await;
    assert!(matches!(next(&mut r.slow).await, Update::ResyncRequired));
    let mut rows = Vec::new();
    r.slow.resync(|_, s| rows.push(s.clone())).unwrap();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(rows, r.q.all().unwrap());
    let updates = r.q.report().updates;
    ip("link set newdev mtu 1401");
    ip("link set newdev mtu 1500");
    sleep(Duration::from_millis(30)).await;
    assert_eq!(updates, r.q.report().updates);
    println!("PASS V22 V23 V26 V30");
    overflow();
    r.wait(|| matches!(r.q.report().sync, SyncState::Lost(_)))
        .await;
    println!("lost {:?}", r.q.report());
    assert!(r.q.all().unwrap().is_empty());
    change(&mut r.fast, NAME).await;
    ip("link del newdev");
    let recovery = commit(
        &c,
        Settings {
            mtu: Some(1431),
            ..base()
        },
    );
    r.applied(recovery).await;
    assert_eq!(r.row().mtu, 1431);
    r.applied(commit(&c, base())).await;
    println!("PASS T31 commit while Lost");
    assert!(r.q.get("newdev").unwrap().is_none());
    assert!(r.q.report().recoveries >= 1);
    change(&mut r.fast, NAME).await;
    println!("PASS V27");
    // The manager has a 256-key subscription. Overflow it twice, including
    // removals, and verify both the latest target and stale retries.
    for add in [true, false] {
        let mut tx = c.c.begin();
        for i in 0..257 {
            tx.edit(&c.t, format!("missing{i}"), add.then(Settings::default))
                .unwrap();
        }
        let report = r.settled(c.c.commit(&mut tx).unwrap().version).await;
        assert_eq!(report.applications.len(), if add { 258 } else { 1 });
    }
    println!("PASS T31 config overflow");
    ip("link add dev restore31 index 79 type dummy");
    let mut tx = c.c.begin();
    tx.edit(
        &c.t,
        "restore31".into(),
        Some(Settings {
            mtu: Some(1470),
            admin: Some(Admin::Up),
            addresses: vec![addr("203.0.113.1")],
        }),
    )
    .unwrap();
    r.settled(c.c.commit(&mut tx).unwrap().version).await;
    for i in [80, 80] {
        ip("link del restore31");
        ip(&format!("link add dev restore31 index {i} type dummy"));
        r.wait(|| {
            r.q.get("restore31").unwrap().is_some_and(|row| {
                row.index == i
                    && row.mtu == 1470
                    && row.admin == Admin::Up
                    && row.addresses.contains(&addr("203.0.113.1"))
            }) && ip("-4 addr show restore31").contains("203.0.113.1/24")
        })
        .await;
    }
    let mut tx = c.c.begin();
    tx.edit(&c.t, "restore31".into(), None).unwrap();
    r.settled(c.c.commit(&mut tx).unwrap().version).await;
    assert!(r.q.get("restore31").unwrap().unwrap().addresses.is_empty());
    ip("link del restore31");
    println!("PASS T31 restore following changed and reused ifindex");
    let path = std::path::PathBuf::from(std::env::var("T10_STARTUP").unwrap());
    let v = c.c.save(&path).unwrap();
    r.stop().await;
    commit(
        &c,
        Settings {
            mtu: Some(1299),
            ..base()
        },
    );
    assert!(ip("link show veth_nos").contains("mtu 1500"));
    ip("link set veth_nos mtu 1333");
    let startup = Fixture::open(Some(&path));
    let restarted = Rig::start(&startup);
    restarted.applied(v).await;
    assert_eq!(restarted.row().mtu, 1500);
    let mut remove = startup.c.begin();
    remove.edit(&startup.t, NAME.into(), None).unwrap();
    restarted
        .settled(startup.c.commit(&mut remove).unwrap().version)
        .await;
    assert!(restarted.row().addresses.contains(&addr("192.0.2.1")));
    restarted.stop().await;
    println!("PASS V19 V33 startup restored, pre-existing address retained");
}
