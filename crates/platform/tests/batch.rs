use nos_platform::data::{Mutation::*, Outcome::*, *};
use std::num::NonZeroUsize;
use std::sync::{
    Arc, Barrier,
    atomic::{AtomicUsize, Ordering},
};
use std::task::{Context, Wake, Waker};
use std::thread;

struct Rows<V>(std::marker::PhantomData<V>);
impl<V> TableSpec for Rows<V> {
    type Key = usize;
    type Entry = V;
    const NAME: &'static str = "rows";
}

#[test]
fn mixed_results_borrow_non_clone_and_scan() {
    #[derive(Debug)]
    struct Value(usize);
    let (mut w, r) = share_table(Table::<Rows<Value>>::new());
    assert!(w.apply_batch(vec![]).unwrap().is_empty());
    assert_eq!(r.version(), Ok(0));
    let results = w
        .apply_batch(vec![
            Insert(1, Value(1)),
            Insert(2, Value(2)),
            Insert(1, Value(3)),
            Update(2, Value(4)),
            Update(3, Value(5)),
            Remove(3),
            Upsert(4, Value(6)),
            Upsert(4, Value(7)),
            Remove(2),
        ])
        .unwrap();
    assert!(matches!(
        &results[..],
        [
            Inserted,
            Inserted,
            Rejected(WriteError::AlreadyExists(Value(3))),
            Updated,
            Rejected(WriteError::Missing(Value(5))),
            MissingRemove,
            Upserted(None),
            Upserted(Some(Value(6))),
            Removed(Value(4))
        ]
    ));
    let mut seen = Vec::new();
    assert_eq!(
        r.with_entries(&[4, 2, 1, 4, 3], |k, v| seen.push((*k, v.map(|x| x.0)))),
        Ok(6)
    );
    assert_eq!(
        seen,
        [
            (4, Some(7)),
            (2, None),
            (1, Some(1)),
            (4, Some(7)),
            (3, None)
        ]
    );
    let mut all = Vec::new();
    assert_eq!(r.with_all(|k, v| all.push((*k, v.0))), Ok(6));
    all.sort();
    assert_eq!(all, [(1, 1), (4, 7)]);
}

fn capacity(n: usize) -> NonZeroUsize {
    NonZeroUsize::new(n).unwrap()
}

#[test]
fn independent_tokio_consumers_and_slow_overflow() {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .build()
        .unwrap()
        .block_on(async {
            let (mut w, r) = share_table(Table::<Rows<usize>>::new());
            let mut slow = r.subscribe(capacity(2)).unwrap();
            slow.resync(|_, _| {}).unwrap();
            let barrier = Arc::new(tokio::sync::Barrier::new(4));
            let mut tasks = Vec::new();
            for _ in 0..3 {
                let mut sub = r.subscribe(capacity(3)).unwrap();
                let reader = r.clone();
                let barrier = barrier.clone();
                tasks.push(tokio::spawn(async move {
                    sub.resync(|_, _| {}).unwrap();
                    for i in 1..=100 {
                        barrier.wait().await;
                        let SubscriptionUpdate::Changes { keys, version } =
                            sub.next().await.unwrap()
                        else {
                            panic!()
                        };
                        assert_eq!(keys, [1, 2, 3].into());
                        assert_eq!(version, 5 * i);
                        let mut fields = Vec::new();
                        assert_eq!(
                            reader.with_entries(&[1, 2, 3], |_, v| fields.push(v.copied())),
                            Ok(version)
                        );
                        tokio::task::yield_now().await;
                        assert_eq!(fields, [Some(i as usize), Some(i as usize), None]);
                    }
                }));
            }
            for i in 1..=100 {
                barrier.wait().await;
                w.apply_batch(vec![
                    Upsert(1, 0),
                    Upsert(1, i),
                    Upsert(2, i),
                    Insert(3, i),
                    Remove(3),
                    Remove(4),
                ])
                .unwrap();
                if i == 1 {
                    assert!(matches!(
                        slow.next().await,
                        Ok(SubscriptionUpdate::ResyncRequired)
                    ));
                    slow.resync(|_, _| {}).unwrap();
                }
            }
            for task in tasks {
                task.await.unwrap();
            }
            assert!(matches!(
                slow.next().await,
                Ok(SubscriptionUpdate::ResyncRequired)
            ));
            assert_eq!(slow.resync(|_, _| {}), Ok(500));
        });
}

#[test]
fn readers_registration_and_resync_during_batch() {
    #[derive(Debug)]
    struct Gate(Option<Arc<Barrier>>, usize);
    impl Drop for Gate {
        fn drop(&mut self) {
            if let Some(b) = &self.0 {
                b.wait();
                b.wait();
            }
        }
    }
    let gate = Arc::new(Barrier::new(6));
    let (mut w, r) = share_table(Table::<Rows<Gate>>::new());
    w.insert(1, Gate(Some(gate.clone()), 0)).unwrap();
    let mut old = r.subscribe(capacity(3)).unwrap();
    old.resync(|_, _| {}).unwrap();
    thread::scope(|scope| {
        scope.spawn(|| {
            w.apply_batch(vec![
                Insert(2, Gate(None, 2)),
                Update(1, Gate(None, 1)),
                Insert(3, Gate(None, 3)),
            ])
            .unwrap()
        });
        for _ in 0..3 {
            scope.spawn(|| {
                gate.wait();
                gate.wait();
                let mut fields = Vec::new();
                assert_eq!(
                    r.with_entries(&[1, 2, 3], |_, v| fields.push(v.unwrap().1)),
                    Ok(4)
                );
                assert_eq!(fields, [1, 2, 3]);
            });
        }
        let new = scope.spawn(|| {
            gate.wait();
            gate.wait();
            r.subscribe(capacity(3)).unwrap()
        });
        let sync = scope.spawn(|| {
            gate.wait();
            let (mut independent, other) = share_table(Table::<Rows<usize>>::new());
            independent.upsert(0, 1).unwrap();
            assert_eq!(other.version(), Ok(1));
            gate.wait();
            let mut sum = 0;
            assert_eq!(old.resync(|_, v| sum += v.1), Ok(4));
            assert_eq!(sum, 6);
        });
        sync.join().unwrap();
        let mut new = new.join().unwrap();
        let mut sum = 0;
        assert_eq!(new.resync(|_, v| sum += v.1), Ok(4));
        assert_eq!(sum, 6);
    });
    w.apply_batch(vec![Remove(1)]).unwrap();
    assert!(
        matches!(std::pin::pin!(old.next()).poll(&mut Context::from_waker(Waker::noop())),
        std::task::Poll::Ready(Ok(SubscriptionUpdate::Changes{keys,version:5})) if keys==[1].into())
    );
}

#[test]
fn panic_wakes_waiter_and_drops_unexecuted_inputs() {
    #[derive(Debug)]
    struct Bomb(bool, Arc<AtomicUsize>);
    impl Drop for Bomb {
        fn drop(&mut self) {
            self.1.fetch_add(1, Ordering::SeqCst);
            assert!(!self.0);
        }
    }
    struct Signal(AtomicUsize);
    impl Wake for Signal {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let drops = Arc::new(AtomicUsize::new(0));
    let (mut w, r) = share_table(Table::<Rows<Bomb>>::new());
    w.insert(1, Bomb(true, drops.clone())).unwrap();
    let mut sub = r.subscribe(capacity(3)).unwrap();
    sub.resync(|_, _| {}).unwrap();
    let signal = Arc::new(Signal(AtomicUsize::new(0)));
    let waker = Waker::from(signal.clone());
    let mut cx = Context::from_waker(&waker);
    let mut next = std::pin::pin!(sub.next());
    assert!(next.as_mut().poll(&mut cx).is_pending());
    let bomb = || Bomb(false, drops.clone());
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            w.apply_batch(vec![
                Insert(2, bomb()),
                Update(1, bomb()),
                Insert(3, bomb()),
            ])
            .unwrap();
        }))
        .is_err()
    );
    assert_eq!(signal.0.load(Ordering::SeqCst), 1);
    assert!(matches!(
        next.poll(&mut cx),
        std::task::Poll::Ready(Err(Poisoned))
    ));
    assert_eq!(r.version(), Err(Poisoned));
    assert!(w.apply_batch(vec![Insert(4, bomb())]).is_err());
    assert_eq!(drops.load(Ordering::SeqCst), 3);
}

#[test]
fn million_exact_values() {
    let (mut w, r) = share_table(Table::<Rows<usize>>::new());
    for start in (0..1_000_000).step_by(1000) {
        let ops = (start..start + 1000).map(|k| Insert(k, k ^ 123)).collect();
        assert!(w.apply_batch(ops).unwrap().iter().all(|x| *x == Inserted));
    }
    assert_eq!(r.len(), Ok(1_000_000));
    for start in (0..1_000_000).step_by(1000) {
        let keys: Vec<_> = (start..start + 1000).collect();
        assert_eq!(
            r.with_entries(&keys, |k, v| assert_eq!(v.copied(), Some(k ^ 123))),
            Ok(1_000_000)
        );
    }
}

#[test]
fn explicit_suppression_preserves_original_and_plain_upsert_still_changes() {
    #[derive(Debug)]
    struct Sample(usize, usize);
    impl PartialEq for Sample {
        fn eq(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }
    let (mut w, r) = share_table(Table::<Rows<Sample>>::new());
    assert_eq!(w.upsert_if_changed(1, Sample(1, 10)), Ok(true));
    let mut sub = r.subscribe(capacity(1)).unwrap();
    sub.resync(|_, _| {}).unwrap();
    assert_eq!(w.upsert_if_changed(1, Sample(1, 20)), Ok(false));
    assert_eq!(r.with_entry(&1, |v| v.unwrap().1), Ok(10));
    assert_eq!(r.version(), Ok(1));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(std::pin::pin!(sub.next()).poll(&mut cx).is_pending());
    assert_eq!(w.upsert_if_changed(1, Sample(2, 30)), Ok(true));
    assert!(matches!(std::pin::pin!(sub.next()).poll(&mut cx),
        std::task::Poll::Ready(Ok(SubscriptionUpdate::Changes{keys,version:2})) if keys==[1].into()));
    w.upsert(1, Sample(2, 30)).unwrap();
    w.update(1, Sample(2, 30)).unwrap();
    assert_eq!(r.version(), Ok(4));
}

#[test]
fn resync_holding_read_lock_then_batch_wakes_after_unlock() {
    struct Check(ReadHandle<Rows<usize>>, AtomicUsize);
    impl Wake for Check {
        fn wake(self: Arc<Self>) {
            assert_eq!(self.0.version(), Ok(3));
            self.1.fetch_add(1, Ordering::SeqCst);
        }
    }
    let (mut w, r) = share_table(Table::<Rows<usize>>::new());
    w.insert(1, 1).unwrap();
    let mut waiting = r.subscribe(capacity(2)).unwrap();
    waiting.resync(|_, _| {}).unwrap();
    let signal = Arc::new(Check(r.clone(), AtomicUsize::new(0)));
    let waker = Waker::from(signal.clone());
    let mut cx = Context::from_waker(&waker);
    let mut next = std::pin::pin!(waiting.next());
    assert!(next.as_mut().poll(&mut cx).is_pending());
    let mut sub = r.subscribe(capacity(2)).unwrap();
    let gate = Barrier::new(2);
    thread::scope(|scope| {
        scope.spawn(|| {
            gate.wait();
            w.apply_batch(vec![Update(1, 2), Insert(2, 3)]).unwrap();
        });
        assert_eq!(
            sub.resync(|k, v| {
                gate.wait();
                assert_eq!((*k, *v), (1, 1));
            }),
            Ok(1)
        );
    });
    assert_eq!(signal.1.load(Ordering::SeqCst), 1);
    assert!(matches!(
        next.poll(&mut cx),
        std::task::Poll::Ready(Ok(SubscriptionUpdate::Changes { version: 3, .. }))
    ));
    assert!(matches!(std::pin::pin!(sub.next()).poll(&mut cx),
        std::task::Poll::Ready(Ok(SubscriptionUpdate::Changes{keys,version:3})) if keys==[1,2].into()));
}
