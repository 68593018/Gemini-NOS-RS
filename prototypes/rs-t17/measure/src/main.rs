//! Paired measurements. Only this benchmark knows both paths.
use lab_platform::{core::*, data::Tables};
use std::{collections::HashMap, hint::black_box, sync::Arc, time::Instant};
use tokio::{sync::Barrier, task::yield_now};
struct Rows<const I: usize>;
impl<const I: usize> TableSpec for Rows<I> {
    type Key = u32;
    type Entry = u64;
    const NAME: &'static str = NAMES[I];
}
type W = WriteHandle<Rows<0>>;
fn elapsed(t: Instant) -> u128 {
    t.elapsed().as_nanos()
}

fn register<const I: usize>(d: &mut Tables, public: bool) -> WriteHandle<Rows<I>> {
    if public {
        d.create_with::<Rows<I>, _>(HashMap::new()).unwrap()
    } else {
        let (w, r) = share_table(Table::new());
        black_box(r);
        w
    }
}
macro_rules! sizes {
    ($($n:literal),*)=>{
        const NAMES:[&str;100]=[$(stringify!($n)),*];
        fn setup(count:usize,public:bool){
            let reps=100;
            let t=Instant::now();
            for _ in 0..reps{
                let mut d=Tables::default();
                $(let _keep=if $n<count {Some(register::<$n>(&mut d,public))}else{None};)*
                black_box(d.prepare().unwrap());
            }
            println!("setup {public} {count} {reps} {}",elapsed(t));
        }
    };
}
sizes!(
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49,
    50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73,
    74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97,
    98, 99
);

fn point(n: u32, public: bool, read: impl Fn(u32) -> u64) {
    let t = Instant::now();
    let mut sum = 0;
    for i in 0..1_000_000u32 {
        sum += read(black_box(i.wrapping_mul(2654435761) % n));
    }
    println!("get {public} {n} 1000000 {} {sum}", elapsed(t));
}
fn prefill(n: u32, mut w: W) -> W {
    for k in 0..n {
        w.upsert(k, k as u64).unwrap();
    }
    w
}
fn lookup(n: u32, public: bool) {
    let reps = 100_000;
    if public {
        let mut d = Tables::default();
        let _w = prefill(n, register::<0>(&mut d, true));
        let req = d.require::<Rows<0>>();
        let d = d.prepare().unwrap();
        let t = Instant::now();
        for _ in 0..reps {
            black_box(d.reader(&req).unwrap());
        }
        println!("acquire true {n} {reps} {}", elapsed(t));
        let r = d.reader(&req).unwrap();
        drop(d);
        point(n, true, |k| r.get(&k).unwrap().unwrap());
    } else {
        let (w, r) = share_table(Table::new());
        let _w = prefill(n, w);
        let t = Instant::now();
        for _ in 0..reps {
            black_box(r.clone());
        }
        println!("acquire false {n} {reps} {}", elapsed(t));
        point(n, false, |k| r.with_entry(&k, |x| *x.unwrap()).unwrap());
    }
}

async fn update(public: bool) {
    // Expand the same workload against concrete and erased subscriptions.
    macro_rules! run {
        ($writer:expr,$reader:expr) => {
            let mut w: W = $writer;
            let r = $reader;
            let mut sub = r.subscribe(64.try_into().unwrap()).unwrap();
            sub.resync(&mut |_: &u32, _: &u64| {}).unwrap();
            let t = Instant::now();
            for i in 0..100_000u32 {
                w.upsert(i % 1000, i as u64).unwrap();
                let SubscriptionUpdate::Changes { keys, version } = sub.next().await.unwrap()
                else {
                    panic!()
                };
                assert!(keys.contains(&(i % 1000)) && version == u64::from(i) + 1);
            }
            println!("notify {public} 1000 100000 {}", elapsed(t));
        };
    }
    if public {
        let mut d = Tables::default();
        let w = register::<0>(&mut d, true);
        let req = d.require::<Rows<0>>();
        let d = d.prepare().unwrap();
        run!(w, d.reader(&req).unwrap());
    } else {
        let (w, r) = share_table(Table::new());
        run!(w, r);
    }
}
async fn mixed(
    public: bool,
    k: usize,
    mut w: W,
    read: impl Fn(u32) -> u64 + Send + Clone + 'static,
) {
    let gate = Arc::new(Barrier::new(k + 1));
    let mut readers = Vec::new();
    for _ in 0..k {
        let r = read.clone();
        let b = gate.clone();
        readers.push(tokio::spawn(async move {
            b.wait().await;
            let mut total = 0;
            for key in 0..100_000u32 {
                let value = r(key);
                assert!(value == u64::from(key) || value == u64::from(key) + 1);
                total += value;
                if key % 128 == 127 {
                    yield_now().await;
                }
            }
            total
        }));
    }
    let t = Instant::now();
    let worker = tokio::spawn(async move {
        gate.wait().await;
        for key in 0..100_000u32 {
            assert_eq!(w.upsert(key, u64::from(key) + 1).unwrap(), Some(key.into()));
            if key % 128 == 127 {
                yield_now().await;
            }
        }
        w
    });
    let writer = worker.await.unwrap();
    let mut total = 0;
    for job in readers {
        total += job.await.unwrap();
    }
    let wall = elapsed(t);
    black_box(writer);
    println!("mixed {public} {k} 100000 {wall} {total}");
}
async fn concurrent(k: usize, public: bool) {
    if public {
        let mut d = Tables::default();
        let w = prefill(100_000, register::<0>(&mut d, true));
        let req = d.require::<Rows<0>>();
        let r = d.prepare().unwrap().reader(&req).unwrap();
        mixed(true, k, w, move |key| r.get(&key).unwrap().unwrap()).await
    } else {
        let (w, r) = share_table(Table::new());
        mixed(false, k, prefill(100_000, w), move |key| {
            r.with_entry(&key, |x| *x.unwrap()).unwrap()
        })
        .await
    }
}

fn instances(public: bool) {
    let t = Instant::now();
    for _ in 0..100 {
        if public {
            let group: Vec<_> = (0..16)
                .map(|i| {
                    let mut d = Tables::default();
                    let mut w = register::<0>(&mut d, true);
                    let req = d.require::<Rows<0>>();
                    w.upsert(0, i).unwrap();
                    (d.prepare().unwrap(), req, w)
                })
                .collect();
            for (i, (d, req, _)) in group.iter().enumerate() {
                assert_eq!(d.reader(req).unwrap().get(&0).unwrap(), Some(i as u64));
            }
        } else {
            let group: Vec<_> = (0..16)
                .map(|i| {
                    let (mut w, r) = share_table(Table::<Rows<0>>::new());
                    w.upsert(0, i).unwrap();
                    (w, r)
                })
                .collect();
            for (i, (_, r)) in group.iter().enumerate() {
                assert_eq!(
                    r.clone().with_entry(&0, |x| x.copied()).unwrap(),
                    Some(i as u64)
                );
            }
        }
    }
    println!("instances {public} 16 100 {}", elapsed(t));
}

fn main() -> lab_platform::Result<()> {
    lab_platform::run(async {
        let trial: usize = std::env::args().nth(2).unwrap().parse().unwrap();
        let order = if trial % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        };
        for public in order {
            instances(public);
            for count in [1, 10, 100] {
                setup(count, public);
            }
            for n in [1_000, 10_000, 100_000, 1_000_000] {
                lookup(n, public);
            }
            update(public).await;
            for k in [1, 4, 8, 16] {
                concurrent(k, public).await;
            }
        }
        Ok(())
    })
}
