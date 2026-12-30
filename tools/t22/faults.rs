//! Fault injection. Inspect poisoned state only in an isolated, discarded fixture.
use super::*;
use crate::data::{PatriciaTrie, SubscriptionUpdate, Tables, metrics};
use nos_contract::PrefixKey;
use std::{
    num::NonZeroUsize as Size,
    panic::{AssertUnwindSafe, catch_unwind},
    time::Duration,
};

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
struct Key(u8, u8); // Deliberately length first. Length 7 injects a missing bit.
impl PrefixKey for Key {
    const MAX_BITS: u16 = 8;
    fn prefix_len(&self) -> u16 {
        self.0.into()
    }
    fn bit_at(&self, i: u16) -> Option<bool> {
        (i < 8 && !(self.0 == 7 && i == 3)).then(|| self.1 & (128 >> i) != 0)
    }
}

#[test]
fn invalid_order_is_detectable() {
    let mut t = PatriciaTrie::default();
    t.insert(Key(1, 128), 1);
    t.insert(Key(8, 0), 2);
    assert!(!t.iter().map(|(k, _)| k).is_sorted());
}

// Separate, checked synthetic ingress. Both boundaries share validation.
#[derive(Debug, serde::Deserialize)]
#[serde(try_from = "(u8,u8)")]
struct Checked(u8, u8);
impl TryFrom<(u8, u8)> for Checked {
    type Error = &'static str;
    fn try_from((len, bits): (u8, u8)) -> Result<Self, Self::Error> {
        if len > 8 || bits as u16 & ((1u16 << (8 - len)) - 1) != 0 {
            Err("invalid prefix")
        } else {
            Ok(Self(len, bits))
        }
    }
}
#[test]
fn ingress() {
    for len in 0..=9u8 {
        for bits in 0..=255u8 {
            let valid = len <= 8 && bits.trailing_zeros() >= u32::from(8 - len);
            assert_eq!(Checked::try_from((len, bits)).is_ok(), valid);
            let decoded = serde_json::from_str::<Checked>(&format!("[{len},{bits}]"));
            assert_eq!(decoded.is_ok(), valid);
            if let Ok(Checked(l, b)) = decoded {
                assert_eq!((l, b), (len, bits));
            }
        }
    }
}

struct Rows;
impl TableSpec for Rows {
    type Key = Key;
    type Entry = u32;
    const NAME: &'static str = "fault";
}
#[test]
fn invalid_single_and_interrupted_batch() {
    for bad in [Key(9, 0), Key(1, 1), Key(7, 0)] {
        for batch in [false, true] {
            let (mut w, r) = share_table(Table::<Rows, _>::with_storage(PatriciaTrie::default()));
            let mut sub = r.subscribe(Size::MIN).unwrap();
            assert_eq!(sub.resync(|_, _| panic!()), Ok(0));
            let good = Key(8, 3);
            metrics::take();
            assert!(
                catch_unwind(AssertUnwindSafe(|| {
                    if batch {
                        w.apply_batch(vec![
                            Mutation::Insert(good.clone(), 1),
                            Mutation::Upsert(bad.clone(), 2),
                            Mutation::Remove(good.clone()),
                        ])
                        .unwrap();
                    } else {
                        w.upsert(bad.clone(), 2).unwrap();
                    }
                }))
                .is_err()
            );
            let counts = metrics::take();
            assert_eq!((counts[3], counts[4]), (0, 1));
            {
                let g = r.0.data.read().err().unwrap().into_inner();
                assert_eq!(g.version, u64::from(batch));
                assert_eq!(g.table.get(&good), batch.then_some(&1));
                println!(
                    "{bad:?} batch={batch} rows={} version={} record=0 wake=1",
                    g.table.len(),
                    g.version
                );
            }
            assert_eq!(r.version(), Err(Poisoned));
            assert_eq!(w.upsert(good, 4), Err(Poisoned));
            assert_eq!(sub.resync(|_, _| panic!()), Err(Poisoned));
        }
    }
}
#[derive(Debug)]
struct Bomb;
impl PartialEq for Bomb {
    fn eq(&self, _: &Self) -> bool {
        panic!("comparison")
    }
}
struct Values;
impl TableSpec for Values {
    type Key = u32;
    type Entry = Bomb;
    const NAME: &'static str = "values";
}
#[test]
fn unwinding_tasks_and_callback_isolation() {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            for poison in [false, true] {
                let mut t = Tables::new();
                let mut w = t.create::<Values>().unwrap();
                let mut sibling = t.create::<Rows>().unwrap();
                let req = t.require::<Values>();
                let sr = t.require::<Rows>();
                let p = t.prepare().unwrap();
                let r = p.reader(&req).unwrap();
                let mut other = Tables::new();
                let mut independent = other.create::<Values>().unwrap();
                let req2 = other.require::<Values>();
                let r2 = other.prepare().unwrap().reader(&req2).unwrap();
                w.upsert(1, Bomb).unwrap();
                assert!(
                    catch_unwind(AssertUnwindSafe(|| r.with_entry(&1, |_| panic!("reader"))))
                        .is_err()
                );
                assert_eq!(r.version(), Ok(1));
                let mut sub = r.subscribe(Size::MIN).unwrap();
                assert_eq!(sub.resync(|_, _| {}), Ok(1));
                let waiter = tokio::spawn(async move { sub.next().await });
                tokio::task::yield_now().await;
                assert!(!waiter.is_finished());
                let task = tokio::spawn(async move {
                    if poison {
                        w.upsert_if_changed(1, Bomb).unwrap();
                    }
                    panic!("outside write lock");
                });
                assert!(task.await.unwrap_err().is_panic());
                let update = tokio::time::timeout(Duration::from_secs(2), waiter)
                    .await
                    .unwrap()
                    .unwrap();
                if poison {
                    assert!(matches!(update, Err(Poisoned)));
                    assert_eq!(r.len(), Err(Poisoned));
                } else {
                    assert!(matches!(update, Ok(SubscriptionUpdate::Closed)));
                    assert_eq!(r.len(), Ok(1));
                }
                independent.upsert(2, Bomb).unwrap();
                sibling.upsert(Key(8, 0), 4).unwrap();
                assert_eq!(p.reader(&sr).unwrap().version(), Ok(1));
                assert_eq!(r2.with_entry(&2, |x| x.is_some()), Ok(true));
            }
        });
}
