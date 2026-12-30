use super::*;
use crate::data::SubscriptionUpdate::*;
use std::{num::NonZeroUsize, time::Duration};
fn cap(n: usize) -> NonZeroUsize {
    NonZeroUsize::new(n).unwrap()
}
fn run(f: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(10), f)
                .await
                .unwrap()
        })
}
async fn quiet<S: TableSpec>(s: &mut ConfigSubscription<S>) {
    assert!(
        tokio::time::timeout(Duration::from_millis(2), s.next())
            .await
            .is_err()
    )
}
fn sync<S: TableSpec>(s: &mut ConfigSubscription<S>) -> u64 {
    s.resync(|_, _| Ok(())).unwrap()
}
async fn changes<S: TableSpec<Key = u64>>(s: &mut ConfigSubscription<S>, v: u64, want: &[u64]) {
    let Changes { keys, version } = s.next().await.unwrap() else {
        panic!("delta")
    };
    assert_eq!(version, v);
    assert_eq!(keys, want.iter().copied().collect());
}
#[test]
fn merge_overflow_close() {
    run(async {
        let l = lab(1);
        let mut a = l.a.subscribe(cap(2)).unwrap();
        let mut b = l.b.subscribe(cap(2)).unwrap();
        let mut slow = l.a.subscribe(cap(1)).unwrap();
        assert!(matches!(a.next().await, Ok(ResyncRequired)));
        assert_eq!(
            a.resync(|_, _| Err(ConfigError::Execution)),
            Err(ConfigError::Execution)
        );
        assert!(matches!(a.next().await, Ok(ResyncRequired)));
        for v in [sync(&mut a), sync(&mut b), sync(&mut slow)] {
            assert_eq!(v, 0)
        }
        for v in 2..=20 {
            l.center.commit(&mut l.gen_edit(1, Some(v))).unwrap();
            changes(&mut a, v - 1, &[1]).await;
        }
        changes(&mut slow, 19, &[1]).await;
        l.center.commit(&mut l.gen_edit(2, Some(3))).unwrap();
        l.center.commit(&mut l.gen_edit(1, None)).unwrap();
        changes(&mut a, 21, &[1, 2]).await;
        changes(&mut b, 21, &[1, 2]).await;
        assert_eq!(l.read(1), Ok((21, None)));
        l.center.commit(&mut l.one(3, Some(1))).unwrap();
        assert!(matches!(slow.next().await, Ok(ResyncRequired)));
        assert!(matches!(slow.next().await, Ok(ResyncRequired)));
        assert_eq!(sync(&mut slow), 22);
        quiet(&mut b).await;
        l.center.commit(&mut l.gen_edit(2, None)).unwrap();
        changes(&mut b, 23, &[2]).await;
        changes(&mut slow, 23, &[2]).await;
        drop(l);
        changes(&mut a, 23, &[2, 3]).await;
        assert!(matches!(a.next().await, Ok(Closed)));
    });
}
#[test]
fn effective_only() {
    run(async {
        let l = lab(1);
        let mut a = l.a.subscribe(cap(8)).unwrap();
        sync(&mut a);
        let mut stale = l.one(1, Some(4));
        let mut mixed = l.one(1, Some(3));
        mixed.edit(&l.a, 2, Some(5)).unwrap();
        l.center.commit(&mut l.one(1, Some(3))).unwrap();
        changes(&mut a, 1, &[1]).await;
        l.center.commit(&mut mixed).unwrap();
        changes(&mut a, 2, &[2]).await;
        assert!(matches!(
            l.center.commit(&mut stale),
            Err(ConfigError::Conflict(_))
        ));
        assert!(l.center.commit(&mut l.one(1, None)).is_err());
        l.center.commit(&mut l.center.begin()).unwrap();
        let mut same = l.one(1, Some(6));
        l.center.commit(&mut l.one(1, Some(6))).unwrap();
        changes(&mut a, 3, &[1]).await;
        assert_eq!(l.center.commit(&mut same).unwrap().changed, 0);
        probe::FAIL.set(Some(3));
        assert_eq!(
            l.center.commit(&mut l.gen_edit(1, Some(9))),
            Err(ConfigError::Execution)
        );
        probe::FAIL.set(None);
        quiet(&mut a).await;
        l.center.commit(&mut l.one(2, None)).unwrap();
        changes(&mut a, 4, &[2]).await;
    })
}
#[test]
fn parked_faults() {
    run(async {
        for i in 0..6 {
            let l = counted(1);
            let mut s = l.b.subscribe(cap(2)).unwrap();
            sync(&mut s);
            let job = tokio::spawn(async move { s.next().await });
            tokio::task::yield_now().await;
            assert!(!job.is_finished());
            match i {
                0 => {
                    READ_PANIC.set(true);
                    assert_eq!(l.a.with_entry(&1, |_| ()), Err(ConfigError::Panicked));
                    READ_PANIC.set(false);
                }
                1 => {
                    let mut tx = l.one(1, Some(2));
                    PANIC.set(true);
                    assert_eq!(l.center.commit(&mut tx), Err(ConfigError::Panicked));
                    PANIC.set(false);
                }
                2 => {
                    probe::FAIL.set(Some(1));
                    probe::UNDO.set(true);
                    assert_eq!(
                        l.center.commit(&mut l.one(1, Some(2))),
                        Err(ConfigError::UndoFailed)
                    );
                    probe::FAIL.set(None);
                    probe::UNDO.set(false);
                }
                3 => {
                    let mut s = l.a.subscribe(cap(1)).unwrap();
                    assert_eq!(s.resync(|_, _| panic!("visit")), Err(ConfigError::Panicked));
                }
                4 => {
                    let mut state = l.center.instance.state.write().unwrap();
                    let writer = state
                        .writers
                        .get_mut(&TypeId::of::<A>())
                        .unwrap()
                        .downcast_mut::<WriteHandle<A, Counted>>()
                        .unwrap();
                    PANIC.set(true);
                    assert!(catch_unwind(AssertUnwindSafe(|| writer.upsert(1, 2))).is_err());
                    PANIC.set(false);
                    drop(state);
                    assert_eq!(l.a.with_entry(&1, |_| ()), Err(ConfigError::Poisoned));
                }
                _ => {
                    drop(l);
                    assert!(matches!(job.await.unwrap(), Ok(Closed)));
                    continue;
                }
            }
            assert!(matches!(job.await.unwrap(), Err(ConfigError::Unavailable)));
            isolated(&l);
        }
    })
}
#[test]
fn racing_snapshot() {
    let l = Arc::new(lab(1));
    let mut s = l.a.subscribe(cap(4)).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let writer = thread::spawn({
        let l = l.clone();
        let b = barrier.clone();
        move || {
            let mut tx = l.gen_edit(1, Some(2));
            b.wait();
            l.center.commit(&mut tx).unwrap()
        }
    });
    assert_eq!(
        s.resync(|_, v| {
            assert_eq!(*v, 1);
            assert_eq!(l.read(1), Err(ConfigError::Reentrant));
            barrier.wait();
            assert!(l.center.instance.state.try_write().is_err());
            Ok(())
        }),
        Ok(0)
    );
    assert_eq!(writer.join().unwrap().version, 1);
    run(changes(&mut s, 1, &[1]));
}
#[test]
fn concurrent_registration_and_take() {
    let l = Arc::new(lab(2));
    let mut threads = vec![];
    for key in [1, 2] {
        let l = l.clone();
        threads.push(thread::spawn(move || {
            for i in 2..=2001 {
                l.center.commit(&mut l.gen_edit(key, Some(i))).unwrap();
            }
        }));
    }
    run(async {
        let mut s = l.a.subscribe(cap(2)).unwrap();
        let mut cache = HashMap::new();
        let mut last = s
            .resync(|k, v| {
                cache.insert(*k, *v);
                Ok(())
            })
            .unwrap();
        while last < 4000 {
            let Changes { keys, version } = s.next().await.unwrap() else {
                panic!()
            };
            assert!(version > last);
            last = version;
            for k in keys {
                let (v, value) = l.read(k).unwrap();
                assert!(v >= last);
                cache.insert(k, value.unwrap());
            }
        }
        assert_eq!(cache, HashMap::from([(1, 2001), (2, 2001)]));
    });
    for t in threads {
        t.join().unwrap()
    }
    assert!(!l.center.instance.subscribers.active());
}
mod key {
    include!("../t21/key.rs");
}
#[test]
fn trie() {
    use key::*;
    let mut b = ConfigTables::default();
    let token = b
        .register::<Nets<32>, _>(crate::data::PatriciaTrie::default(), |_, _| Ok(()))
        .unwrap();
    let c = b.freeze().unwrap();
    let t = c.table(&token).unwrap();
    let mut s = t.subscribe(cap(1)).unwrap();
    sync(&mut s);
    let k = Net::host(1);
    assert_eq!(k.last(), k);
    let mut tx = c.begin();
    tx.edit(&t, k, Some(4)).unwrap();
    c.commit(&mut tx).unwrap();
    run(async {
        assert!(matches!(s.next().await,Ok(Changes{keys,version:1}) if keys.contains(&k)))
    });
}

#[test]
fn no_spurious_wake() {
    use std::sync::atomic::AtomicUsize;
    use std::task::{Context, Poll, Wake, Waker};
    struct Counter(AtomicUsize);
    impl Wake for Counter {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    let l = lab(1);
    let other = lab(1);
    let mut s = l.b.subscribe(cap(2)).unwrap();
    sync(&mut s);
    let count = Arc::new(Counter(AtomicUsize::new(0)));
    let w = Waker::from(count.clone());
    let mut cx = Context::from_waker(&w);
    let mut f = std::pin::pin!(s.next());
    assert!(f.as_mut().poll(&mut cx).is_pending());
    l.center.commit(&mut l.one(1, Some(3))).unwrap();
    other
        .center
        .commit(&mut other.gen_edit(1, Some(2)))
        .unwrap();
    probe::FAIL.set(Some(3));
    assert!(l.center.commit(&mut l.gen_edit(1, Some(4))).is_err());
    probe::FAIL.set(None);
    assert_eq!(count.0.load(Ordering::Relaxed), 0);
    l.center.commit(&mut l.gen_edit(1, Some(5))).unwrap();
    assert_eq!(count.0.load(Ordering::Relaxed), 1);
    assert!(matches!(
        f.as_mut().poll(&mut cx),
        Poll::Ready(Ok(Changes { version: 2, .. }))
    ));
}
#[test]
fn million_incremental() {
    let l = counted(1000000);
    let mut s = l.a.subscribe(cap(1)).unwrap();
    sync(&mut s);
    ITER.take();
    WRITES.take();
    l.center.commit(&mut l.one(7, Some(9))).unwrap();
    run(changes(&mut s, 1, &[7]));
    assert_eq!((ITER.take(), WRITES.take()), (0, 1));
}
