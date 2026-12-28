use nos_platform::data::{
    Poisoned, ReadHandle, Subscription, SubscriptionUpdate, Table, TableSpec, WriteHandle,
    share_table,
};
use std::collections::HashSet;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Wake, Waker};
use std::thread;
use std::time::Duration;
use tokio::runtime::Builder;
use tokio::time::timeout;

type Update = SubscriptionUpdate<u32>;
struct Numbers;
#[derive(Debug)]
struct Value(u32);
impl TableSpec for Numbers {
    type Key = u32;
    type Entry = Value;
    const NAME: &'static str = "numbers";
}

fn run(test: impl Future<Output = ()>) {
    Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            timeout(Duration::from_secs(30), test)
                .await
                .expect("subscription stalled");
        });
}

fn capacity(n: usize) -> NonZeroUsize {
    NonZeroUsize::new(n).unwrap()
}

fn setup(
    n: usize,
) -> (
    WriteHandle<Numbers>,
    ReadHandle<Numbers>,
    Subscription<Numbers>,
) {
    let (writer, reader) = share_table(Table::<Numbers>::new());
    let mut sub = reader.subscribe(capacity(n)).unwrap();
    assert_eq!(sub.resync(|_, _| panic!("expected empty table")), Ok(0));
    (writer, reader, sub)
}

fn value(reader: &ReadHandle<Numbers>, key: u32) -> Option<u32> {
    reader.with_entry(&key, |v| v.map(|x| x.0)).unwrap()
}

fn changes(update: Update, version: u64, expected: &[u32]) {
    let Update::Changes {
        keys,
        version: actual,
    } = update
    else {
        panic!("unexpected {update:?}")
    };
    assert_eq!(actual, version);
    assert_eq!(keys, expected.iter().copied().collect::<HashSet<_>>());
}

// Poll exactly once before triggering a write. Observe the actual wake, not a
// timer-driven re-poll that might conceal a lost notification.
#[derive(Default)]
struct Signal(AtomicBool);
impl Wake for Signal {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}
fn waiting(mut future: std::pin::Pin<&mut impl Future>) -> Arc<Signal> {
    let signal = Arc::new(Signal::default());
    let waker = Waker::from(signal.clone());
    assert!(
        future
            .as_mut()
            .poll(&mut Context::from_waker(&waker))
            .is_pending()
    );
    signal
}

#[test]
fn successful_and_rejected_writes_have_exact_versions() {
    run(async {
        let (mut w, r, mut sub) = setup(2);
        w.insert(1, Value(10)).unwrap();
        changes(sub.next().await.unwrap(), 1, &[1]);
        assert_eq!(r.version(), Ok(1));
        assert_eq!(value(&r, 1), Some(10));
        {
            let mut next = std::pin::pin!(sub.next());
            let signal = waiting(next.as_mut());
            assert!(w.insert(1, Value(20)).is_err());
            assert!(w.update(2, Value(20)).is_err());
            assert!(w.remove(&3).unwrap().is_none());
            assert_eq!(r.version(), Ok(1));
            assert!(!signal.0.load(Ordering::SeqCst));
            w.update(1, Value(10)).unwrap();
            assert!(signal.0.load(Ordering::SeqCst));
            changes(next.await.unwrap(), 2, &[1]);
        }
        w.upsert(2, Value(3)).unwrap();
        changes(sub.next().await.unwrap(), 3, &[2]);
        w.upsert(2, Value(4)).unwrap();
        changes(sub.next().await.unwrap(), 4, &[2]);
        w.remove(&2).unwrap();
        changes(sub.next().await.unwrap(), 5, &[2]);
        assert_eq!(value(&r, 2), None);
        assert_eq!(r.version(), Ok(5));
    });
}

#[test]
fn independent_consumers_coalesce_and_read_latest_non_clone_values() {
    run(async {
        let (mut w, r, mut a) = setup(2);
        let mut b = r.subscribe(capacity(2)).unwrap();
        b.resync(|_, _| {}).unwrap();
        w.insert(1, Value(1500)).unwrap();
        changes(a.next().await.unwrap(), 1, &[1]);
        w.update(1, Value(1600)).unwrap();
        w.upsert(2, Value(2)).unwrap();
        w.update(1, Value(9000)).unwrap();
        changes(b.next().await.unwrap(), 4, &[1, 2]);
        changes(a.next().await.unwrap(), 4, &[1, 2]);
        assert_eq!(value(&r, 1), Some(9000));
        let mut next = std::pin::pin!(b.next());
        waiting(next.as_mut());
    });
}

#[test]
fn cancel_before_and_after_wakeup_then_wait_again() {
    run(async {
        let (mut w, _, mut sub) = setup(2);
        {
            let mut cancelled = std::pin::pin!(sub.next());
            waiting(cancelled.as_mut());
        }
        {
            let mut cancelled = std::pin::pin!(sub.next());
            let signal = waiting(cancelled.as_mut());
            w.insert(1, Value(2)).unwrap();
            assert!(signal.0.load(Ordering::SeqCst));
        }
        changes(sub.next().await.unwrap(), 1, &[1]);
        let mut next = std::pin::pin!(sub.next());
        let signal = waiting(next.as_mut());
        let writer = thread::spawn(move || {
            w.update(1, Value(3)).unwrap();
            w
        })
        .join()
        .unwrap();
        assert!(signal.0.load(Ordering::SeqCst));
        drop(writer);
        changes(next.await.unwrap(), 2, &[1]);
    });
}

#[test]
fn concurrent_writes_while_consuming_detached_batch() {
    run(async {
        let (mut w, r, mut sub) = setup(2);
        w.insert(1, Value(1)).unwrap();
        let first = sub.next().await.unwrap();
        let t = thread::spawn(move || {
            w.update(1, Value(2)).unwrap();
            w.insert(2, Value(3)).unwrap();
        });
        changes(first, 1, &[1]);
        t.join().unwrap();
        changes(sub.next().await.unwrap(), 3, &[1, 2]);
        assert_eq!(value(&r, 1), Some(2));
        assert!(matches!(sub.next().await, Ok(Update::Closed)));
    });
}

#[test]
fn registration_gap_and_sync_races_preserve_final_state() {
    run(async {
        let mut table = Table::<Numbers>::new();
        table.insert(1, Value(10)).unwrap();
        table.insert(2, Value(20)).unwrap();
        let (mut w, r) = share_table(table);
        let mut sub = r.subscribe(capacity(1)).unwrap();
        assert!(matches!(sub.next().await, Ok(Update::ResyncRequired)));
        // A separate thread commits between registration and the first read.
        thread::scope(|s| {
            s.spawn(|| {
                w.update(1, Value(11)).unwrap();
                w.remove(&2).unwrap();
            });
        });
        assert_eq!(r.version(), Ok(2));
        for cycle in 0..16 {
            if cycle != 0 {
                w.insert(2, Value(0)).unwrap();
                w.remove(&2).unwrap();
                w.update(1, Value(11)).unwrap();
            }
            assert!(matches!(sub.next().await, Ok(Update::ResyncRequired)));
            let before = r.version().unwrap();
            let mut seen = Vec::new();
            thread::scope(|scope| {
                let (start, go) = std::sync::mpsc::sync_channel(0);
                let (ready, attempt) = std::sync::mpsc::sync_channel(0);
                let writer = &mut w;
                scope.spawn(move || {
                    go.recv_timeout(Duration::from_secs(5)).unwrap();
                    ready.send(()).unwrap();
                    writer.update(1, Value(12)).unwrap();
                });
                let version = sub
                    .resync(|k, v| {
                        seen.push((*k, v.0));
                        start.send(()).unwrap();
                        attempt.recv_timeout(Duration::from_secs(5)).unwrap();
                    })
                    .unwrap();
                assert_eq!(version, before);
            });
            assert_eq!(seen, [(1, 11)]);
            changes(sub.next().await.unwrap(), before + 1, &[1]);
            assert_eq!(value(&r, 1), Some(12));
        }
    });
}

#[test]
fn overflow_is_local_sticky_and_recoverable() {
    run(async {
        let (mut w, r, mut slow) = setup(1);
        let mut fast = r.subscribe(capacity(1)).unwrap();
        fast.resync(|_, _| {}).unwrap();
        for i in 0..32 {
            w.insert(i, Value(i)).unwrap();
            changes(fast.next().await.unwrap(), u64::from(i) + 1, &[i]);
        }
        assert!(matches!(slow.next().await, Ok(Update::ResyncRequired)));
        assert!(
            catch_unwind(AssertUnwindSafe(
                || slow.resync(|_, _| panic!("scan cancelled"))
            ))
            .is_err()
        );
        assert!(matches!(slow.next().await, Ok(Update::ResyncRequired)));
        let mut seen = HashSet::new();
        assert_eq!(
            slow.resync(|k, v| {
                assert_eq!(*k, v.0);
                seen.insert(*k);
            }),
            Ok(32)
        );
        assert_eq!(seen.len(), 32);
        w.remove(&0).unwrap();
        changes(slow.next().await.unwrap(), 33, &[0]);
    });
}

#[test]
fn independent_versions_and_close_after_drain_or_resync() {
    run(async {
        let (mut w, r, mut a) = setup(1);
        let (other, reader, mut b) = setup(1);
        w.insert(1, Value(42)).unwrap();
        assert_eq!(reader.version(), Ok(0));
        assert_eq!(r.version(), Ok(1));
        {
            let mut wait = std::pin::pin!(b.next());
            let signal = waiting(wait.as_mut());
            drop(other);
            assert!(signal.0.load(Ordering::SeqCst));
            assert!(matches!(wait.await, Ok(Update::Closed)));
        }
        let mut initial = r.subscribe(capacity(1)).unwrap();
        drop(w);
        changes(a.next().await.unwrap(), 1, &[1]);
        assert!(matches!(a.next().await, Ok(Update::Closed)));
        assert!(matches!(initial.next().await, Ok(Update::ResyncRequired)));
        assert_eq!(initial.resync(|_, v| assert_eq!(v.0, 42)), Ok(1));
        assert!(matches!(initial.next().await, Ok(Update::Closed)));
        assert_eq!(value(&r, 1), Some(42));
    });
}

#[test]
fn write_panic_wakes_waiters_and_invalidates_pending_changes() {
    #[derive(Debug)]
    struct Bomb(bool);
    impl Drop for Bomb {
        fn drop(&mut self) {
            assert!(!self.0, "panic while replacing entry");
        }
    }
    struct Bombs;
    impl TableSpec for Bombs {
        type Key = u32;
        type Entry = Bomb;
        const NAME: &'static str = "bombs";
    }
    run(async {
        let (mut w, r) = share_table(Table::<Bombs>::new());
        let mut pending = r.subscribe(capacity(1)).unwrap();
        pending.resync(|_, _| {}).unwrap();
        w.insert(1, Bomb(true)).unwrap();
        let mut sub = r.subscribe(capacity(1)).unwrap();
        sub.resync(|_, _| {}).unwrap();
        let mut next = std::pin::pin!(sub.next());
        let signal = waiting(next.as_mut());
        assert!(catch_unwind(AssertUnwindSafe(|| w.update(1, Bomb(false)))).is_err());
        assert!(signal.0.load(Ordering::SeqCst));
        assert!(matches!(next.await, Err(Poisoned)));
        assert!(matches!(pending.next().await, Err(Poisoned)));
        assert_eq!(pending.resync(|_, _| {}), Err(Poisoned));
        assert_eq!(r.version(), Err(Poisoned));
        assert!(r.subscribe(capacity(1)).is_err());
        assert!(w.remove(&1).is_err());
    });
}

#[test]
fn hundred_thousand_keys_converge() {
    run(async {
        const COUNT: u32 = 100_000;
        let (mut w, r, mut sub) = setup(COUNT as usize);
        for i in 0..COUNT {
            w.insert(i, Value(i)).unwrap();
        }
        for i in 0..COUNT {
            if i % 2 == 0 {
                w.remove(&i).unwrap();
            } else {
                w.update(i, Value(i + 1)).unwrap();
            }
        }
        let Update::Changes { keys, version } = sub.next().await.unwrap() else {
            panic!("expected changes")
        };
        assert_eq!(version, 200_000);
        assert_eq!(keys.len(), COUNT as usize);
        for i in 0..COUNT {
            assert!(keys.contains(&i));
            assert_eq!(value(&r, i), (i % 2 == 1).then_some(i + 1));
        }
    });
}

#[test]
fn tokio_waiter_wakes_to_overflow_not_an_event_count() {
    run(async {
        let (mut writer, _, mut sub) = setup(1);
        let (ready, parked) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move {
            let mut ready = Some(ready);
            let mut next = std::pin::pin!(sub.next());
            std::future::poll_fn(|cx| {
                let status = next.as_mut().poll(cx);
                if status.is_pending()
                    && let Some(tx) = ready.take()
                {
                    tx.send(()).unwrap();
                }
                status
            })
            .await
        });
        parked.await.unwrap();
        // The single-thread runtime cannot resume the waiter between writes.
        writer.insert(1, Value(1)).unwrap();
        writer.insert(2, Value(2)).unwrap();
        assert!(matches!(task.await.unwrap(), Ok(Update::ResyncRequired)));
    });
}
