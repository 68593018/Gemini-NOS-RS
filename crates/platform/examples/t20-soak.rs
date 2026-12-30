//! Run both storage types in one instance. Every batch is one observable epoch.
#[path = "../../../tools/t21/key.rs"]
mod key;
#[path = "../../../tools/t21/soak.rs"]
mod prefixes;
use nos_platform::data::*;
use std::{
    collections::BTreeMap,
    fs,
    num::NonZeroUsize as Size,
    ops::Bound::*,
    time::{Duration, Instant},
};
use tokio::{
    runtime::{Builder, Handle},
    task::yield_now,
    time::sleep,
};

struct Rows<const TREE: bool>;
impl<const T: bool> TableSpec for Rows<T> {
    type Key = u32;
    type Entry = u64;
    const NAME: &'static str = if T { "tree" } else { "hash" };
}
const N: u32 = 64;
fn sample(epoch: u64) -> u32 {
    (epoch.wrapping_mul(6364136223846793005) >> 32) as u32
}
const STEP: u64 = N as u64 + 2;

fn check<const T: bool>(s: &mut PublicSubscription<Rows<T>>) -> u64 {
    let mut epoch = None;
    let mut seen = 0u64;
    let v = s
        .resync(|&k, &value| {
            assert!(k < N);
            assert_eq!(*epoch.get_or_insert(value), value);
            seen |= 1 << k;
        })
        .unwrap();
    assert_eq!(v, epoch.unwrap_or(0) * STEP);
    assert_eq!(seen, if v == 0 { 0 } else { u64::MAX });
    v
}

async fn load<const T: bool, B: Storage<Key = u32, Entry = u64>>(
    mut w: WriteHandle<Rows<T>, B>,
    r: Reader<Rows<T>>,
    ordered: Option<OrderedReader<Rows<T>>>,
    duration: Duration,
) {
    let mut fast = r.subscribe(Size::new(N as usize + 32).unwrap()).unwrap();
    let mut slow = r.subscribe(Size::MIN).unwrap();
    assert_eq!(check(&mut fast), 0);
    assert_eq!(check(&mut slow), 0);
    let ack = tokio::spawn(async move {
        let (mut last, mut deliveries) = (0, 0u64);
        loop {
            match fast.next().await.unwrap() {
                SubscriptionUpdate::Closed => return (last, deliveries),
                SubscriptionUpdate::Changes { version, keys } => {
                    assert!(version > last && version % STEP == 0);
                    assert!(keys.len() > N as usize && (0..N).all(|k| keys.contains(&k)));
                    assert!(keys.iter().all(|k| *k < N + 32));
                    last = version;
                    deliveries += 1;
                }
                _ => panic!("unexpected overflow"),
            }
        }
    });
    let observer = r.clone();
    let sync = tokio::spawn(async move {
        let (mut last, mut scans) = (0, 0u64);
        loop {
            match slow.next().await.unwrap() {
                SubscriptionUpdate::Closed => return (last, scans),
                SubscriptionUpdate::ResyncRequired => {
                    let v = check(&mut slow);
                    assert!(v > last);
                    last = v;
                    scans += 1;
                    if scans % 32 == 0 {
                        let copy = observer.clone();
                        assert!(check(&mut copy.subscribe(Size::MIN).unwrap()) >= last);
                        assert!(
                            copy.with_entry(&0, |x| x.copied().unwrap()).unwrap() >= last / STEP
                        );
                    }
                    if let Some(o) = &ordered {
                        let mut epoch = None;
                        let mut expected = 48;
                        let page = o
                            .page(
                                (Unbounded, Unbounded),
                                Some(&47),
                                Size::new(16).unwrap(),
                                |&k, &x| {
                                    assert_eq!(k, expected);
                                    expected += 1;
                                    assert_eq!(*epoch.get_or_insert(x), x);
                                },
                            )
                            .unwrap();
                        assert_eq!((page.count, page.last_key), (16, Some(63)));
                        assert!(epoch.unwrap() >= last / STEP);
                        o.seek(&63, |v| assert_eq!(v.unwrap().0, &63)).unwrap();
                    }
                    yield_now().await;
                }
                _ => panic!("missing overflow"),
            }
        }
    });
    let start = Instant::now();
    let mut epoch = 0;
    while start.elapsed() < duration {
        epoch += 1;
        let mut batch: Vec<_> = (0..N).map(|k| Mutation::Upsert(k, epoch)).collect();
        let temp = N + sample(epoch) % 32;
        batch.rotate_left((sample(epoch) % N) as usize);
        batch.extend([Mutation::Insert(temp, epoch), Mutation::Remove(temp)]);
        assert_eq!(w.apply_batch(batch).unwrap().len(), STEP as usize);
        assert_eq!(
            r.with_entry(&(sample(epoch) % N), |x| x.copied()).unwrap(),
            Some(epoch)
        );
        if epoch % 8 == 0 {
            sleep(Duration::from_millis(1)).await;
        } else {
            yield_now().await;
        }
    }
    drop(w);
    let version = epoch * STEP;
    assert_eq!(r.version().unwrap(), version);
    assert_eq!(r.len().unwrap(), N as usize);
    let (a, deliveries) = ack.await.unwrap();
    let (b, scans) = sync.await.unwrap();
    assert_eq!((a, b), (version, version));
    assert!(deliveries > 0 && scans > 0);
    println!(
        "PASS tree={T} ms={} batches={epoch} mutations={version} rows={} version={version} deliveries={deliveries} resync={scans} pages={}",
        start.elapsed().as_millis(),
        r.len().unwrap(),
        if T { scans } else { 0 }
    );
}

fn resources(t: Instant) {
    let stat = fs::read_to_string("/proc/self/stat").unwrap();
    let ticks: u64 = stat
        .split_whitespace()
        .skip(13)
        .take(2)
        .map(|s| s.parse::<u64>().unwrap())
        .sum();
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
        "ms={} ticks={ticks} rss={} pss={} threads={} fd={} tasks={}",
        t.elapsed().as_millis(),
        field("Rss:"),
        field("Pss:"),
        fs::read_dir("/proc/self/task").unwrap().count(),
        fs::read_dir("/proc/self/fd").unwrap().count(),
        Handle::current().metrics().num_alive_tasks()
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
        _ => panic!("runtime"),
    }
    .unwrap();
    rt.block_on(async {
        let mut t = Tables::new();
        let h = t.create::<Rows<false>>().unwrap();
        let b = t.create_ordered::<Rows<true>, _>(BTreeMap::new()).unwrap();
        let a = t.require::<Rows<false>>();
        let c = t.require::<Rows<true>>();
        let d = t.require_ordered::<Rows<true>>();
        let tries = (args.get(3).map(String::as_str) == Some("prefix")).then(|| {
            (
                prefixes::launch::<32>(&mut t),
                prefixes::launch::<128>(&mut t),
            )
        });
        let p = t.prepare().unwrap();
        let start = Instant::now();
        resources(start);
        let one = tokio::spawn(load(h, p.reader(&a).unwrap(), None, duration));
        let two = tokio::spawn(load(
            b,
            p.reader(&c).unwrap(),
            Some(p.reader(&d).unwrap()),
            duration,
        ));
        let extra = tries.map(|(v4, v6)| [v4(&p, duration), v6(&p, duration)]);
        drop(p);
        while start.elapsed() < duration {
            sleep(Duration::from_secs(10).min(duration.saturating_sub(start.elapsed()))).await;
            resources(start);
        }
        one.await.unwrap();
        two.await.unwrap();
        if let Some(tasks) = extra {
            for task in tasks {
                task.await.unwrap();
            }
        }
        for _ in 0..100 {
            if Handle::current().metrics().num_alive_tasks() == 0 {
                break;
            }
            sleep(Duration::from_millis(1)).await;
        }
        resources(start);
        assert_eq!(Handle::current().metrics().num_alive_tasks(), 0);
    });
    drop(rt);
    println!(
        "runtime dropped threads={} fd={}",
        fs::read_dir("/proc/self/task").unwrap().count(),
        fs::read_dir("/proc/self/fd").unwrap().count()
    );
}
