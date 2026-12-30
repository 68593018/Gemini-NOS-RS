//! Test composition only. All configuration comes through a standalone client.
use nos_forwarding as forwarding;
use nos_interface as interface;
use nos_management::Configuration;
use nos_management::server::{Management, Queries, Server};
use nos_model_forwarding::FibTable;
use nos_model_interface::InterfaceTable;
use nos_model_route::RibTable;
use nos_platform::{
    config::tables::HistoryLimits,
    data::{Table, share_table},
    linux::{self, Events, Linux},
};
use nos_route as route;
use std::{fs, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    sync::{oneshot, watch},
    time::sleep,
};
fn sockets() -> linux::Result<(Linux, Events)> {
    Ok((Linux::connect()?, Events::subscribe()?))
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
fn resources(node: &str) -> usize {
    let fd = fs::read_dir("/proc/self/fd").unwrap().count();
    let rss = fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|s| s.starts_with("VmRSS"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .to_owned();
    let ticks = fs::read_to_string("/proc/self/stat")
        .unwrap()
        .split_whitespace()
        .skip(13)
        .take(2)
        .collect::<Vec<_>>()
        .join("+");
    println!(
        "{node} fd={fd} tasks={} rss_kib={rss} ticks={ticks}",
        tokio::runtime::Handle::current()
            .metrics()
            .num_alive_tasks()
    );
    fd
}
async fn run() {
    let node = std::env::args().nth(1).unwrap();
    let file = |s: &str| PathBuf::from(format!("{node}.{s}"));
    let path = fs::canonicalize(".").unwrap().join(file("sock"));
    linux::set_forwarding(true).unwrap();
    let baseline = resources(&node);
    let c = Arc::new(
        Configuration::product(
            &file("startup"),
            HistoryLimits {
                records: 128,
                keys: 10000,
            },
        )
        .unwrap(),
    );
    let (w, t) = share_table(Table::<InterfaceTable>::new());
    let (im, iq) = interface::Manager::new(
        c.interfaces.subscribe(256.try_into().unwrap()).unwrap(),
        w,
        t.clone(),
        sockets,
    )
    .unwrap();
    let (is, ir) = oneshot::channel();
    let ij = tokio::spawn(im.run(ir));
    let (_ib, r) = watch::channel(route::Input {
        table: t,
        status: iq.subscribe(),
    });
    let (w, t) = share_table(Table::<RibTable>::new());
    let (rm, rq) = route::Manager::new(
        c.routes.subscribe(256.try_into().unwrap()).unwrap(),
        r,
        1.try_into().unwrap(),
        w,
        t.clone(),
    )
    .unwrap();
    let (rs, rr) = oneshot::channel();
    let rj = tokio::spawn(rm.run(rr));
    let (_rb, r) = watch::channel(forwarding::Input {
        table: t,
        status: rq.subscribe(),
    });
    let (w, t) = share_table(Table::<FibTable>::new());
    let (fm, fq) = forwarding::Manager::new(r, 1.try_into().unwrap(), w, t, sockets).unwrap();
    let (fsend, fr) = oneshot::channel();
    let fj = tokio::spawn(fm.run(fr));
    let management = Arc::new(Management::new(
        c,
        Queries {
            interface: iq,
            route: rq,
            forwarding: fq,
        },
        file("startup"),
    ));
    loop {
        let server = Server::bind(&path, management.clone(), 16).await.unwrap();
        let (stop, rx) = oneshot::channel();
        let j = tokio::spawn(server.run(rx));
        while !file("pause").exists() && !file("stop").exists() {
            if file("sample").exists() {
                resources(&node);
                fs::remove_file(file("sample")).unwrap();
            }
            sleep(Duration::from_millis(5)).await;
        }
        stop.send(()).unwrap();
        j.await.unwrap().unwrap();
        assert!(!path.exists());
        if file("stop").exists() {
            break;
        }
        resources(&node);
        while file("pause").exists() {
            sleep(Duration::from_millis(5)).await;
        }
    }
    fsend.send(()).unwrap();
    fj.await.unwrap().unwrap();
    rs.send(()).unwrap();
    rj.await.unwrap().unwrap();
    is.send(()).unwrap();
    ij.await.unwrap().unwrap();
    sleep(Duration::from_millis(20)).await;
    assert_eq!(resources(&node), baseline);
    assert_eq!(
        tokio::runtime::Handle::current()
            .metrics()
            .num_alive_tasks(),
        0
    );
}
