use nos_forwarding as forwarding;
use nos_interface as interface;
use nos_management::Configuration;
use nos_platform::linux::{self, Events, Linux};
use nos_route as route;
use std::{path::Path, time::Duration};
use tokio::sync::{oneshot, watch};

fn unavailable() -> linux::Result<(Linux, Events)> {
    Err(linux::Error::Invalid("startup fault"))
}

#[tokio::test]
async fn downstream_waits_and_stops_after_upstream_start_failure() {
    let cfg = Configuration::product(Path::new("/dev/null/missing"), Default::default());
    assert!(cfg.is_err());
    let path = std::env::temp_dir().join(format!("nos-assembly-{}", std::process::id()));
    let cfg = Configuration::product(&path, Default::default()).unwrap();
    for _ in 0..2 {
        let (im, iq) = interface::Manager::prepare(&cfg.interfaces, unavailable).unwrap();
        let (_it, inputs) = watch::channel(route::Input {
            table: iq.reader().clone(),
            status: iq.subscribe(),
        });
        let (rm, rq) = route::Manager::prepare(&cfg.routes, inputs).unwrap();
        let (_rt, inputs) = watch::channel(forwarding::Input {
            table: rq.reader().clone(),
            status: rq.subscribe(),
        });
        let (fm, fq) = forwarding::Manager::prepare(inputs, unavailable).unwrap();
        assert_eq!(fq.confirmed_rows(0), None);
        assert_eq!(
            tokio::runtime::Handle::current()
                .metrics()
                .num_alive_tasks(),
            0
        );
        let (rs, rr) = oneshot::channel();
        let (fs, fr) = oneshot::channel();
        let (_is, ir) = oneshot::channel();
        let rj = tokio::spawn(rm.run(rr));
        let fj = tokio::spawn(fm.run(fr));
        tokio::time::timeout(Duration::from_secs(5), async {
            while !matches!(rq.report().sync, route::Sync::Waiting(_))
                || !matches!(fq.report().state, forwarding::State::Lost(_))
            {
                tokio::task::yield_now().await;
            }
            assert!(matches!(im.run(ir).await, Err(interface::Error::Linux(_))));
            while rq.report().sync != route::Sync::Waiting(interface::SyncState::Stopped) {
                tokio::task::yield_now().await;
            }
            assert!(rq.all().unwrap().is_empty());
            assert_eq!(fq.confirmed_rows(rq.report().rib_version), None);
            fs.send(()).unwrap();
            fj.await.unwrap().unwrap();
            rs.send(()).unwrap();
            rj.await.unwrap().unwrap();
            assert!(rq.subscribe().closed());
            assert_eq!(fq.report().state, forwarding::State::Stopped);
        })
        .await
        .unwrap();
    }
    assert!(!path.exists());
}
