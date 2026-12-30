//! Disposable test module compiled by scripts/t25.sh latency.
//! Timestamp the consumer itself, without timing the acknowledgement channel.
use super::*;
use crate::data::SubscriptionUpdate;
use std::{
    num::NonZeroUsize,
    sync::mpsc,
    time::{Duration, Instant},
};

#[test]
#[ignore = "two independent centers with parked consumers"]
fn parked_latency() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .build()
        .unwrap();
    probe::TIMING.set(true);
    let labs = [lab(10000), lab(10000)];
    let mut streams = vec![];
    let mut jobs = vec![];
    for l in &labs {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut sub = l.a.subscribe(NonZeroUsize::MIN).unwrap();
        sub.resync(|_, _| Ok(())).unwrap();
        jobs.push(rt.spawn(async move {
            for expected in 1..=16000 {
                let update = sub.next().await.unwrap();
                let at = Instant::now();
                let SubscriptionUpdate::Changes { keys, version } = update else {
                    panic!("expected changes")
                };
                assert_eq!(version, expected);
                assert_eq!(keys.len(), 1);
                assert!(keys.contains(&expected));
                tx.send(at).unwrap();
            }
        }));
        streams.push(rx);
    }
    for round in 0..4 {
        let mut samples = vec![];
        for j in 1..=4000 {
            let key = round * 4000 + j;
            for (l, rx) in labs.iter().zip(&streams) {
                l.center.commit(&mut l.one(key, Some(2))).unwrap();
                let (registration, elapsed) = probe::REGISTER.take().unwrap();
                let end = rx.recv_timeout(Duration::from_secs(3)).unwrap();
                samples.push((end - registration - elapsed).as_nanos());
            }
        }
        samples.sort_unstable();
        println!(
            "LAT,{round},8000,{},{},{},{},{}",
            samples[3999], samples[7599], samples[7919], samples[7991], samples[7999]
        );
    }
    for job in jobs {
        rt.block_on(job).unwrap();
    }
}
