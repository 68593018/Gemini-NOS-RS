//! Inject watch ordering explicitly, including transitions too short to sample
//! from a live producer. Only the namespace test performs kernel mutations.
use super::*;
use crate::forwarding as fw;
use nos_model::{forwarding::FibTable, route::Source};
use nos_platform::{
    data::{Table, share_table},
    linux::{self, Events, Linux},
};
use tokio::time::{Duration, sleep, timeout};

fn source() -> (WriteHandle<RibTable>, watch::Sender<View>, fw::Input) {
    let (w, table) = share_table(Table::<RibTable>::new());
    let (tx, rx) = watch::channel(View::default());
    (
        w,
        tx,
        fw::Input {
            table,
            status: Status(rx),
        },
    )
}
fn signal(tx: &watch::Sender<View>, sync: Sync, v: u64) {
    tx.send_modify(|x| {
        x.report.sync = sync;
        x.report.rib_version = v;
    });
}
async fn until(q: &fw::Query, f: impl Fn(&fw::Report) -> bool) {
    timeout(Duration::from_secs(4), async {
        while !f(&q.report()) {
            sleep(Duration::from_millis(2)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timeout {:?}", q.report()));
}
fn open() -> linux::Result<(Linux, Events)> {
    Ok((Linux::connect()?, Events::subscribe()?))
}
fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn empty_rib_validity_reconnect_and_abort() {
    runtime().block_on(async {
        use std::sync::atomic::{AtomicBool, Ordering};
        static FIRST: AtomicBool = AtomicBool::new(true);
        let (_w, tx, input) = source();
        let (_binding, rx) = watch::channel(input);
        let (w, t) = share_table(Table::<FibTable>::new());
        let (m, q) = fw::Manager::new(rx, NonZeroUsize::MIN, w, t, || {
            if FIRST.swap(false, Ordering::SeqCst) {
                Err(linux::Error::Connection("injected".into()))
            } else {
                open()
            }
        })
        .unwrap();
        let (_stop, rx) = oneshot::channel();
        let j = tokio::spawn(m.run(rx));
        until(&q, |r| matches!(r.state, fw::State::Lost(_))).await;
        until(&q, |r| {
            r.state == fw::State::Waiting && r.route == Sync::Starting
        })
        .await;
        signal(&tx, Sync::Ready, 0);
        until(&q, |r| r.state == fw::State::Ready && r.version == Some(0)).await;
        signal(&tx, Sync::Waiting(SyncState::Starting), 0);
        until(&q, |r| {
            r.state == fw::State::Waiting && matches!(r.route, Sync::Waiting(_))
        })
        .await;
        drop(tx);
        until(&q, |r| r.route == Sync::Stopped).await;
        j.abort();
        assert!(j.await.unwrap_err().is_cancelled());
        assert_eq!(q.report().state, fw::State::Aborted);
        assert_eq!(q.report().stats.writes, 0);
    });
}
#[test]
#[ignore = "requires disposable t12probe namespace"]
fn kernel_lifecycle() {
    runtime().block_on(async {
        let mut l = Linux::connect().unwrap();
        let index = l.link_named("t12probe").await.unwrap().index;
        assert_eq!(l.links().await.unwrap().len(), 2);
        l.set_up(index, true).await.unwrap();
        l.add_address(
            index,
            linux::Prefix::new("192.0.2.1".parse().unwrap(), 24).unwrap(),
        )
        .await
        .unwrap();
        let (mut w, tx, input) = source();
        let (binding, rx) = watch::channel(input.clone());
        let (writer, t) = share_table(Table::<FibTable>::new());
        let (m, q) = fw::Manager::new(rx, NonZeroUsize::MIN, writer, t, open).unwrap();
        let (stop, rx) = oneshot::channel();
        let j = tokio::spawn(m.run(rx));
        until(&q, |r| r.state == fw::State::Waiting).await;
        let p = Prefix::new("198.51.100.1".parse().unwrap(), 32).unwrap();
        let e = Entry {
            destination: p,
            source: Source::Static,
            next_hop: NextHop {
                gateway: Some("192.0.2.2".parse().unwrap()),
                interface: "t12probe".into(),
                index,
            },
        };
        let mut bad = e.clone();
        bad.destination = Prefix::new("198.51.100.2".parse().unwrap(), 32).unwrap();
        bad.next_hop.gateway = Some("203.0.113.2".parse().unwrap());
        w.upsert(p, e.clone()).unwrap();
        w.upsert(bad.destination, bad.clone()).unwrap();
        until(&q, |r| r.stats.overflows > 0).await;
        assert_eq!(q.report().stats.writes, 0);
        signal(&tx, Sync::Ready, 1);
        sleep(Duration::from_millis(20)).await;
        assert_eq!(q.report().stats.writes, 0);
        signal(&tx, Sync::Ready, 2);
        until(&q, |r| r.state == fw::State::Ready).await;
        assert_eq!(q.application(p), Some(fw::Application::Installed));
        assert!(matches!(
            q.application(bad.destination),
            Some(fw::Application::Failed(_))
        ));
        assert!(q.get(bad.destination).unwrap().is_none());
        println!("overflow and per-path rejection {:?}", q.report());
        w.remove(&bad.destination).unwrap();
        signal(&tx, Sync::Ready, 3);
        until(&q, |r| r.state == fw::State::Ready && r.version == Some(3)).await;
        let before = q.report().stats.writes;
        signal(&tx, Sync::Computing, 3);
        until(&q, |r| {
            r.state == fw::State::Waiting && r.route == Sync::Computing
        })
        .await;
        assert!(q.get(p).unwrap().is_some());
        signal(&tx, Sync::Waiting(SyncState::Stopped), 3);
        signal(&tx, Sync::Ready, 3);
        until(&q, |r| r.state == fw::State::Ready).await;
        assert_eq!(q.report().stats.writes, before);
        signal(&tx, Sync::Waiting(SyncState::Stopped), 3);
        until(&q, |r| r.state == fw::State::Waiting && r.remaining == 0).await;
        assert!(q.get(p).unwrap().is_none());
        assert!(
            l.routes(Some(254))
                .await
                .unwrap()
                .iter()
                .all(|r| r.protocol != fw::PROTOCOL)
        );
        signal(&tx, Sync::Ready, 3);
        until(&q, |r| r.state == fw::State::Ready && r.remaining == 1).await;
        drop(tx);
        until(&q, |r| r.route == Sync::Stopped && r.remaining == 0).await;
        let (mut w2, tx2, input2) = source();
        w2.upsert(p, e.clone()).unwrap();
        signal(&tx2, Sync::Ready, 1);
        binding.send_replace(input2);
        until(&q, |r| {
            r.state == fw::State::Ready && r.version == Some(1) && r.remaining == 1
        })
        .await;
        println!("rebound {:?}", q.report());
        // Stop mid-batch. Clean up all acknowledged additions and verify by dump.
        signal(&tx2, Sync::Computing, 1);
        for i in 2..202 {
            let mut row = e.clone();
            row.destination = Prefix::new(std::net::Ipv4Addr::new(198, 51, 100, i), 32).unwrap();
            w2.upsert(row.destination, row).unwrap();
        }
        signal(&tx2, Sync::Ready, 201);
        until(&q, |r| r.version == Some(201)).await;
        stop.send(()).unwrap();
        j.await.unwrap().unwrap();
        assert_eq!(q.report().state, fw::State::Stopped);
        assert!(
            l.routes(Some(254))
                .await
                .unwrap()
                .iter()
                .all(|r| r.protocol != fw::PROTOCOL)
        );
        println!("cleaned {:?}", q.report());
        // Linux puts the loopback prefix in local. Never confirm it as main.
        let lo = l.link_named("lo").await.unwrap();
        l.set_up(lo.index, true).await.unwrap();
        let local = Prefix::new("127.0.0.0".parse().unwrap(), 8).unwrap();
        assert!(
            l.routes(Some(255))
                .await
                .unwrap()
                .iter()
                .any(|r| r.destination.ip == local.network() && r.destination.length() == 8)
        );
        let (mut w, tx, input) = source();
        w.upsert(
            local,
            Entry {
                destination: local,
                source: Source::Connected,
                next_hop: NextHop {
                    gateway: None,
                    interface: "lo".into(),
                    index: lo.index,
                },
            },
        )
        .unwrap();
        w.upsert(p, e).unwrap();
        signal(&tx, Sync::Ready, 2);
        let (_binding, inputs) = watch::channel(input);
        // Fault injection: the request socket cannot be reopened for cleanup.
        use std::sync::atomic::{AtomicBool, Ordering};
        static OPENED: AtomicBool = AtomicBool::new(false);
        let (writer, t) = share_table(Table::<FibTable>::new());
        let (m, q) = fw::Manager::new(inputs.clone(), NonZeroUsize::MIN, writer, t, || {
            if OPENED.swap(true, Ordering::SeqCst) {
                Err(linux::Error::Connection("cleanup fault".into()))
            } else {
                open()
            }
        })
        .unwrap();
        let (stop, rx) = oneshot::channel();
        let j = tokio::spawn(m.run(rx));
        until(&q, |r| r.state == fw::State::Ready && r.remaining == 1).await;
        assert!(q.get(local).unwrap().is_none());
        assert!(matches!(
            q.application(local),
            Some(fw::Application::Failed(_))
        ));
        stop.send(()).unwrap();
        assert!(matches!(j.await.unwrap(), Err(fw::Error::Linux(_))));
        assert!(matches!(q.report().state, fw::State::Lost(_)));
        assert_eq!(q.report().remaining, 1);
        println!("cleanup failure {:?}", q.report());
        let (writer, t) = share_table(Table::<FibTable>::new());
        let (m, q) = fw::Manager::new(inputs, NonZeroUsize::MIN, writer, t, open).unwrap();
        let (stop, rx) = oneshot::channel();
        let j = tokio::spawn(m.run(rx));
        until(&q, |r| r.state == fw::State::Ready).await;
        assert_eq!(q.application(p), Some(fw::Application::Conflict));
        assert_eq!(q.report().stats.writes, 0);
        println!("history and local {:?}", q.report());
        stop.send(()).unwrap();
        j.await.unwrap().unwrap();
        assert!(
            l.routes(Some(254))
                .await
                .unwrap()
                .iter()
                .any(|r| r.protocol == fw::PROTOCOL)
        );
    });
}
