//! Two independent directories, each with concurrent batch, snapshot and change consumers.
use nos_platform::data::*;
use std::{
    fs,
    num::NonZeroUsize,
    time::{Duration, Instant},
};
use tokio::{
    runtime::{Builder, Handle},
    task::yield_now,
    time::sleep,
};

struct Rows;
impl TableSpec for Rows {
    type Key = u32;
    type Entry = (u32, u64);
    const NAME: &'static str = "epoch";
}
const N: u32 = 16;

fn setup() -> (WriteHandle<Rows>, Reader<Rows>) {
    let mut tables = Tables::new();
    let req = tables.require::<Rows>();
    let w = tables.create::<Rows>().unwrap();
    let r = tables.prepare().unwrap().reader(&req).unwrap();
    (w, r)
}

fn snapshot(sub: &mut PublicSubscription<Rows>, id: u32) -> u64 {
    let mut epoch = None;
    let mut seen = 0u32;
    let v = sub
        .resync(|k, &(owner, n)| {
            assert_eq!(owner, id);
            assert_eq!(*epoch.get_or_insert(n), n);
            seen |= 1 << k;
        })
        .unwrap();
    assert_eq!(v, epoch.unwrap_or(0) * u64::from(N));
    assert_eq!(seen, if v == 0 { 0 } else { (1 << N) - 1 });
    v
}

fn resources() {
    let mem = fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    let field = |k: &str| {
        mem.lines()
            .find(|l| l.starts_with(k))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
    };
    println!(
        "rss={} pss={} fd={} threads={} tasks={}",
        field("Rss:"),
        field("Pss:"),
        fs::read_dir("/proc/self/fd").unwrap().count(),
        fs::read_dir("/proc/self/task").unwrap().count(),
        Handle::current().metrics().num_alive_tasks()
    );
}

async fn instance(id: u32, duration: Duration) {
    let (mut writer, r) = setup();
    let mut fast = r.subscribe(NonZeroUsize::new(N as usize).unwrap()).unwrap();
    assert_eq!(snapshot(&mut fast, id), 0);
    let consumer = tokio::spawn(async move {
        let (mut ack, mut deliveries) = (0, 0u64);
        loop {
            match fast.next().await.unwrap() {
                SubscriptionUpdate::Changes { keys, version } => {
                    assert_eq!(keys.len(), N as usize);
                    assert!(keys.iter().all(|k| *k < N));
                    assert!(version > ack && version % u64::from(N) == 0);
                    ack = version;
                    deliveries += 1;
                }
                SubscriptionUpdate::Closed => return (ack, deliveries),
                _ => panic!("unexpected fast overflow"),
            }
        }
    });
    let mut slow = Vec::new();
    for cap in [1, 8] {
        let mut s = r.subscribe(NonZeroUsize::new(cap).unwrap()).unwrap();
        snapshot(&mut s, id);
        slow.push(tokio::spawn(async move {
            let (mut version, mut losses) = (0, 0u64);
            loop {
                match s.next().await.unwrap() {
                    SubscriptionUpdate::Closed => return (version, losses),
                    SubscriptionUpdate::ResyncRequired => {
                        assert!(matches!(
                            s.next().await.unwrap(),
                            SubscriptionUpdate::ResyncRequired
                        ));
                        let v = snapshot(&mut s, id);
                        assert!(v > version);
                        version = v;
                        losses += 1;
                    }
                    _ => panic!("full batch must overflow"),
                }
            }
        }));
    }
    let cached = r.clone();
    let observer = tokio::spawn(async move {
        let mut last = 0;
        let mut scans = 0u64;
        let mut end = cached.subscribe(NonZeroUsize::MIN).unwrap();
        loop {
            let version = snapshot(&mut end, id);
            assert!(version >= last);
            last = version;
            scans += 1;
            if scans % 16 == 0 {
                let mut temporary = cached.subscribe(NonZeroUsize::MIN).unwrap();
                assert!(snapshot(&mut temporary, id) >= version);
            }
            match end.next().await.unwrap() {
                SubscriptionUpdate::Closed => return (last, scans),
                SubscriptionUpdate::ResyncRequired => {}
                _ => panic!("lost overflow"),
            }
            yield_now().await;
        }
    });
    let start = Instant::now();
    let mut next = 10;
    let mut epoch = 0;
    while start.elapsed() < duration {
        epoch += 1;
        let ops = (0..N).map(|k| Mutation::Upsert(k, (id, epoch))).collect();
        let results = writer.apply_batch(ops).unwrap();
        assert_eq!(results.len(), N as usize);
        if epoch % 8 == 0 {
            sleep(Duration::from_millis(1)).await;
        } else {
            yield_now().await;
        }
        if start.elapsed().as_secs() >= next {
            println!(
                "instance={id} seconds={} batches={epoch} version={}",
                start.elapsed().as_secs(),
                r.version().unwrap()
            );
            if id == 1 {
                resources();
            }
            next += 10;
        }
    }
    drop(writer);
    let version = r.version().unwrap();
    assert_eq!(version, epoch * u64::from(N));
    let (ack, deliveries) = consumer.await.unwrap();
    assert_eq!(ack, version);
    let (end, scans) = observer.await.unwrap();
    assert_eq!(end, version);
    let mut losses = Vec::new();
    for task in slow {
        let (v, count) = task.await.unwrap();
        assert_eq!(v, version);
        assert!(count > 0);
        losses.push(count);
    }
    assert!(deliveries > 0 && scans > 0);
    println!(
        "PASS id={id} elapsed_ms={} epoch={epoch} version={version} deliveries={deliveries} scans={scans} recoveries={losses:?}",
        start.elapsed().as_millis()
    );
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let duration = Duration::from_secs(args[2].parse().unwrap());
    let rt = match args[1].as_str() {
        "current" => Builder::new_current_thread().enable_time().build(),
        "multi" => Builder::new_multi_thread()
            .worker_threads(2)
            .enable_time()
            .build(),
        _ => panic!("current or multi"),
    }
    .unwrap();
    rt.block_on(async {
        resources();
        for i in 0..100 {
            let (w, r) = setup();
            let mut s = r.subscribe(NonZeroUsize::MIN).unwrap();
            snapshot(&mut s, i);
            drop(w);
            assert!(matches!(
                s.next().await.unwrap(),
                SubscriptionUpdate::Closed
            ));
        }
        println!("PASS 100 directories");
        let a = tokio::spawn(instance(1, duration));
        let b = tokio::spawn(instance(2, duration));
        a.await.unwrap();
        b.await.unwrap();
        for _ in 0..100 {
            if Handle::current().metrics().num_alive_tasks() == 0 {
                break;
            }
            sleep(Duration::from_millis(1)).await;
        }
        resources();
        assert_eq!(Handle::current().metrics().num_alive_tasks(), 0);
    });
}
