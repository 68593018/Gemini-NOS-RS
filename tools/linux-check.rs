use nos_platform::linux::*;
use std::{
    fs,
    process::Command,
    time::{Duration, Instant},
};
use tokio::time::timeout;
fn main() {
    let expected = std::env::var("T9_NETNS").expect("use scripts/linux-test.sh");
    assert_eq!(
        fs::read_link("/proc/self/ns/net").unwrap().to_str(),
        Some(expected.as_str())
    );
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let mut l = Linux::connect().unwrap();
            let i = l.link_named("veth_a").await.unwrap().index;
            let p = Prefix::new("192.0.2.1".parse().unwrap(), 24).unwrap();
            let r = Route {
                destination: Prefix::new("198.51.100.0".parse().unwrap(), 24).unwrap(),
                gateway: None,
                output: Some(i),
                table: 1001,
                protocol: 99,
                scope: 253,
                kind: 1,
                metric: Some(17),
                supported: true,
            };
            match std::env::args().nth(1).unwrap().as_str() {
                "stress" => stress(l, i, p, r).await,
                "permission" => {
                    assert!(matches!(
                        l.set_mtu(i, 1400).await,
                        Err(Error::Permission(_))
                    ));
                    assert!(matches!(set_forwarding(true), Err(Error::Permission(_))));
                    println!("PASS V26")
                }
                _ => functional(l, i, p, r).await,
            }
        })
}
fn resources() -> usize {
    let count = fs::read_dir("/proc/self/fd").unwrap().count();
    println!(
        "fd={count} {}",
        fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .filter(|s| s.starts_with("VmRSS") || s.starts_with("Threads"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    count
}
async fn stress(mut l: Linux, i: u32, p: Prefix, r: Route) {
    l.set_up(i, true).await.unwrap();
    let mtu = l.link(i).await.unwrap().mtu;
    let before = resources();
    for _ in 0..100 {
        let mut x = Linux::connect().unwrap();
        let _e = Events::subscribe().unwrap();
        x.link(i).await.unwrap();
    }
    assert_eq!(before, resources());
    println!("100 request + subscription cycles passed");
    let mut e = Events::subscribe().unwrap();
    let start = Instant::now();
    let mut rounds = 0;
    let mut counts = [0u64; 3];
    while rounds < 100 || start.elapsed() < Duration::from_secs(300) {
        l.set_mtu(i, 1410).await.unwrap();
        l.add_address(i, p).await.unwrap();
        l.add_route(&r).await.unwrap();
        l.delete_route(&r).await.unwrap();
        l.delete_address(i, p).await.unwrap();
        l.set_mtu(i, mtu).await.unwrap();
        while let Ok(ev) = timeout(Duration::from_millis(3), e.recv()).await {
            counts[match ev.unwrap() {
                Event::LinkUpsert(_) | Event::LinkDeleted(_) => 0,
                Event::AddressAdded(_) | Event::AddressDeleted(_) => 1,
                _ => 2,
            }] += 1;
        }
        rounds += 1;
        if rounds % 500 == 0 {
            println!(
                "elapsed={:?} rounds={rounds} events={counts:?}",
                start.elapsed()
            );
            resources();
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    drop(e);
    assert_eq!(l.link(i).await.unwrap().mtu, mtu);
    assert!(l.addresses(Some(i)).await.unwrap().is_empty());
    assert!(l.routes(Some(r.table)).await.unwrap().is_empty());
    assert_eq!(before, resources());
    println!(
        "PASS V28 elapsed={:?} rounds={rounds} operations={} failures=0 events={counts:?} anomalies=0",
        start.elapsed(),
        rounds * 6
    );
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
    let s = String::from_utf8(out.stdout).unwrap();
    println!("ip {args}\n{s}");
    s
}
async fn wait(e: &mut Events, check: impl Fn(&Event) -> bool) {
    timeout(Duration::from_secs(3), async {
        loop {
            let ev = e.recv().await.unwrap();
            println!("{ev:?}");
            if check(&ev) {
                break;
            }
        }
    })
    .await
    .unwrap();
}
async fn functional(mut l: Linux, i: u32, p: Prefix, mut r: Route) {
    let before = resources();
    let mut e = Events::subscribe().unwrap();
    // Change after bind but before the snapshot and again before draining.
    ip("link add temp0 type dummy");
    assert!(l.links().await.unwrap().iter().any(|x| x.name == "temp0"));
    ip("link del temp0");
    wait(
        &mut e,
        |x| matches!(x,Event::LinkUpsert(y) if y.name=="temp0"),
    )
    .await;
    wait(
        &mut e,
        |x| matches!(x,Event::LinkDeleted(y) if y.name=="temp0"),
    )
    .await;
    assert!(matches!(
        l.link_named("temp0").await,
        Err(Error::NotFound(_))
    ));
    println!("PASS V19 V22");
    assert!(!l.link(i).await.unwrap().admin_up);
    l.set_up(i, true).await.unwrap();
    wait(
        &mut e,
        |x| matches!(x,Event::LinkUpsert(y) if y.index==i && y.admin_up),
    )
    .await;
    l.set_mtu(i, 1420).await.unwrap();
    wait(
        &mut e,
        |x| matches!(x,Event::LinkUpsert(y) if y.index==i && y.mtu==1420),
    )
    .await;
    let link = l.link(i).await.unwrap();
    assert!(
        link.admin_up
            && link.oper_state.is_some()
            && link.mac.unwrap().len() == 6
            && link.mtu == 1420
    );
    assert!(ip("-o link show veth_a").contains("mtu 1420"));
    l.set_mtu(i, 1500).await.unwrap();
    l.set_up(i, false).await.unwrap();
    assert!(!l.link(i).await.unwrap().admin_up);
    l.set_up(i, true).await.unwrap();
    println!("PASS V5 V6 V7");
    l.add_address(i, p).await.unwrap();
    wait(
        &mut e,
        |x| matches!(x,Event::AddressAdded(y) if y.prefix==p),
    )
    .await;
    assert!(ip("-4 addr show dev veth_a").contains("192.0.2.1/24"));
    assert!(
        l.addresses(None)
            .await
            .unwrap()
            .iter()
            .any(|x| x.prefix == p)
    );
    assert!(matches!(l.add_address(i, p).await, Err(Error::Exists(_))));
    assert!(Prefix::new(p.ip, 33).is_err());
    assert!(matches!(
        l.add_address(99999, p).await,
        Err(Error::NotFound(_))
    ));
    assert!(l.addresses(Some(99999)).await.is_err());
    let q = Prefix::new("192.0.2.5".parse().unwrap(), 24).unwrap();
    l.add_address(i, q).await.unwrap();
    assert!(l.delete_address(i, p).await.is_err());
    l.delete_address(i, q).await.unwrap();
    assert!(l.delete_address(i, q).await.is_err());
    assert_eq!(l.addresses(Some(i)).await.unwrap()[0].prefix, p);
    println!("PASS V8 V10");
    let connected = l.routes(None).await.unwrap();
    println!("{connected:?}");
    assert!(connected.iter().any(|x| x.table == 254
        && x.protocol == 2
        && x.output == Some(i)
        && x.destination.ip.to_string() == "192.0.2.0"
        && x.supported));
    ip("route add 198.51.100.0/24 dev veth_a proto 77 metric 18 table 1001");
    ip("route add blackhole 203.0.113.0/24 table 1001");
    let paths = l.routes(Some(1001)).await.unwrap();
    assert_eq!(paths.len(), 2);
    assert!(paths.iter().any(|x| !x.supported && x.kind == 6));
    l.add_route(&r).await.unwrap();
    wait(&mut e, |x| matches!(x,Event::RouteUpsert(y) if *y==r)).await;
    assert!(l.add_route(&r).await.is_err());
    assert!(ip("route show table 1001").contains("metric 17"));
    let foreign = Route {
        protocol: 77,
        ..r.clone()
    };
    assert!(l.delete_route(&foreign).await.is_err());
    assert!(l.replace_route(&foreign).await.is_err());
    let old = r.clone();
    r.gateway = Some("192.0.2.2".parse().unwrap());
    r.scope = 0;
    l.replace_route(&r).await.unwrap();
    wait(&mut e, |x| matches!(x,Event::RouteUpsert(y) if *y==r)).await;
    assert!(ip("route show table 1001").contains("via 192.0.2.2"));
    assert!(l.delete_route(&old).await.is_err());
    l.delete_route(&r).await.unwrap();
    wait(&mut e, |x| matches!(x,Event::RouteDeleted(y) if *y==r)).await;
    assert!(l.delete_route(&r).await.is_err());
    let s = ip("route show table 1001");
    assert!(s.contains("metric 18") && !s.contains("metric 17"));
    ip("route del 198.51.100.0/24 dev veth_a proto 77 metric 18 table 1001");
    ip("route del blackhole 203.0.113.0/24 table 1001");
    r.destination = Prefix::new("0.0.0.0".parse().unwrap(), 0).unwrap();
    r.metric = None;
    l.add_route(&r).await.unwrap();
    assert!(ip("route show table 1001").contains("default via"));
    assert_eq!(l.routes(Some(1001)).await.unwrap(), vec![r.clone()]);
    l.delete_route(&r).await.unwrap();
    r.gateway = Some("203.0.113.1".parse().unwrap());
    let err = l.add_route(&r).await.unwrap_err();
    println!("invalid gateway: {err:?}");
    assert!(matches!(err, Error::Kernel(..)));
    assert!(l.routes(Some(1001)).await.unwrap().is_empty());
    println!("PASS V11 V12 V13 V14 V15 V16 V17 V18 V21");
    l.delete_address(i, p).await.unwrap();
    wait(
        &mut e,
        |x| matches!(x,Event::AddressDeleted(y) if y.prefix==p),
    )
    .await;
    assert!(!ip("-4 addr show dev veth_a").contains("192.0.2.1"));
    println!("PASS V9 V20");
    let initial = forwarding().unwrap();
    set_forwarding(!initial).unwrap();
    assert_ne!(forwarding().unwrap(), initial);
    set_forwarding(initial).unwrap();
    assert_eq!(forwarding().unwrap(), initial);
    println!("PASS V25");
    for n in 0..2048 {
        l.set_mtu(i, 1400 + n % 2).await.unwrap();
    }
    let loss = timeout(Duration::from_secs(2), e.recv())
        .await
        .unwrap()
        .unwrap_err();
    println!("overflow {loss:?}");
    assert!(matches!(loss,Error::Resync(s) if s.contains("ENOBUFS")));
    drop(e);
    assert_eq!(resources(), before);
    let mut e = Events::subscribe().unwrap();
    l.set_mtu(i, 1500).await.unwrap();
    wait(&mut e, |x| matches!(x,Event::LinkUpsert(y) if y.mtu==1500)).await;
    assert_eq!(l.link(i).await.unwrap().mtu, 1500);
    println!("PASS V4 V23 V24");
}
