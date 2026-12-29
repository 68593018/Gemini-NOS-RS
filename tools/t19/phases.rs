//! Hold the writer machine code constant when comparing subscription adapters.
use nos_platform::data::*;
use std::{num::NonZeroUsize, time::Instant};

struct Rows;
impl TableSpec for Rows {
    type Key = u64;
    type Entry = u64;
    const NAME: &'static str = "phases";
}

#[inline(never)]
fn publish(writer: &mut WriteHandle<Rows>, epoch: u64) {
    let changes = (0..32).map(|k| Mutation::Upsert(k, epoch)).collect();
    assert_eq!(writer.apply_batch(changes).unwrap().len(), 32);
}

macro_rules! measure {
    ($path:literal, $pair:expr, $trial:expr, $cap:expr, $count:expr) => {{
        let (mut w, r) = $pair;
        let mut subs: Vec<_> = (0..$count)
            .map(|_| r.subscribe(NonZeroUsize::new($cap).unwrap()).unwrap())
            .collect();
        for s in &mut subs {
            s.resync(|_, _| {}).unwrap();
        }
        let mut write = 0;
        let mut next = 0;
        let mut sync = 0;
        for epoch in 1..=10000 {
            let t = Instant::now();
            publish(&mut w, epoch);
            write += t.elapsed().as_nanos();
            for s in &mut subs {
                let t = Instant::now();
                let update = s.next().await.unwrap();
                next += t.elapsed().as_nanos();
                if $cap == 4 {
                    assert!(matches!(update, SubscriptionUpdate::ResyncRequired));
                    let mut count = 0;
                    let t = Instant::now();
                    let v = s.resync(|_, _| count += 1).unwrap();
                    sync += t.elapsed().as_nanos();
                    assert_eq!((v, count), (32 * epoch, 32));
                } else if let SubscriptionUpdate::Changes { keys, version } = update {
                    assert_eq!((version, keys.len()), (32 * epoch, 32));
                } else {
                    panic!("missing batch");
                }
            }
        }
        println!(
            "{},{},{},{},{write},{next},{sync}",
            $trial, $cap, $count, $path
        );
    }};
}

fn main() {
    println!("trial,capacity,subscribers,path,write_ns,next_ns,resync_ns");
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            for cap in [64, 4] {
                for count in [1, 4, 8] {
                    for trial in 0..4 {
                        for public in [false, true, true, false] {
                            if public {
                                let mut tables = Tables::new();
                                let w = tables.create::<Rows>().unwrap();
                                let req = tables.require::<Rows>();
                                let r = tables.prepare().unwrap().reader(&req).unwrap();
                                measure!("C", (w, r), trial, cap, count);
                            } else {
                                measure!("B", share_table(Table::<Rows>::new()), trial, cap, count);
                            }
                        }
                    }
                }
            }
        });
}
