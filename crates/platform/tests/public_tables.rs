use nos_platform::data::*;
use std::{
    collections::{BTreeMap, HashSet},
    num::NonZeroUsize,
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, Ordering},
    },
    task::{Context, Poll, Wake, Waker},
    thread,
    time::Duration,
};
use tokio::{runtime::Builder, time::timeout};
struct Rows;
struct Alias;
struct Absent;
macro_rules! spec {
    ($s:ty,$name:literal) => {
        impl TableSpec for $s {
            type Key = u32;
            type Entry = u64;
            const NAME: &'static str = $name;
        }
    };
}
spec!(Rows, "rows");
spec!(Alias, "rows");
spec!(Absent, "absent");

fn setup() -> (WriteHandle<Rows>, Reader<Rows>) {
    let mut t = Tables::new();
    let request = t.require::<Rows>();
    let w = t.create::<Rows>().unwrap();
    let prepared = t.prepare().unwrap();
    (w, prepared.reader(&request).unwrap())
}
fn run(f: impl Future<Output = ()>) {
    Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async { timeout(Duration::from_secs(30), f).await.unwrap() });
}
fn cap(n: usize) -> NonZeroUsize {
    NonZeroUsize::new(n).unwrap()
}
fn changes(u: SubscriptionUpdate<u32>, v: u64, expected: &[u32]) {
    let SubscriptionUpdate::Changes { keys, version } = u else {
        panic!("{u:?}")
    };
    assert_eq!(version, v);
    assert_eq!(keys, expected.iter().copied().collect::<HashSet<_>>());
}

#[test]
fn registration_errors_aggregated_and_private_table_invisible() {
    let (_private, _) = share_table(Table::<Absent>::new());
    let mut t = Tables::new();
    t.require::<Absent>();
    t.require::<Alias>();
    t.require_ordered::<Rows>();
    let w = t.create::<Rows>().unwrap();
    assert!(matches!(
        t.create::<Alias>(),
        Err(DirectoryError::WrongSpec("rows"))
    ));
    drop(w);
    assert!(matches!(
        t.create::<Rows>(),
        Err(DirectoryError::Duplicate("rows"))
    ));
    assert_eq!(
        t.prepare().err().unwrap(),
        [
            DirectoryError::Missing("absent"),
            DirectoryError::WrongSpec("rows"),
            DirectoryError::Unsupported("rows", Capability::Ordered)
        ]
    );
}

#[test]
fn same_spec_isolated_even_after_drop() {
    run(async {
        let mut a = Tables::new();
        let mut b = Tables::new();
        let (x, y) = (a.require::<Rows>(), b.require::<Rows>());
        let (mut wa, mut wb) = (a.create::<Rows>().unwrap(), b.create::<Rows>().unwrap());
        let (a, b) = (a.prepare().unwrap(), b.prepare().unwrap());
        assert!(matches!(a.reader(&y), Err(DirectoryError::WrongInstance)));
        assert!(matches!(b.reader(&x), Err(DirectoryError::WrongInstance)));
        let (ra, rb) = (a.reader(&x).unwrap(), b.reader(&y).unwrap());
        drop((a, b, x, y));
        let mut sa = ra.subscribe(cap(1)).unwrap();
        let mut sb = rb.subscribe(cap(1)).unwrap();
        assert_eq!(sa.resync(|_, _| panic!()), Ok(0));
        assert_eq!(sb.resync(|_, _| panic!()), Ok(0));
        wa.upsert(7, 10).unwrap();
        changes(sa.next().await.unwrap(), 1, &[7]);
        assert!(rb.is_empty().unwrap());
        assert_eq!(rb.version(), Ok(0));
        assert!(timeout(Duration::from_millis(5), sb.next()).await.is_err());
        wb.upsert(7, 20).unwrap();
        wb.upsert(7, 30).unwrap();
        changes(sb.next().await.unwrap(), 2, &[7]);
        drop(wa);
        assert_eq!(ra.get_cloned(&7), Ok(Some(10)));
        assert!(matches!(
            sa.next().await.unwrap(),
            SubscriptionUpdate::Closed
        ));
        assert_eq!(rb.get_cloned(&7), Ok(Some(30)));
        drop(rb);
        wb.remove(&7).unwrap();
        drop(wb);
        changes(sb.next().await.unwrap(), 3, &[7]);
        assert!(matches!(
            sb.next().await.unwrap(),
            SubscriptionUpdate::Closed
        ));
    });
}

#[test]
fn last_subscription_owns_non_clone_values_without_writer() {
    struct Token;
    struct Item(Arc<()>);
    impl TableSpec for Token {
        type Key = u32;
        type Entry = Item;
        const NAME: &'static str = "token";
    }
    let mut tables = Tables::new();
    let token = Arc::new(());
    let weak = Arc::downgrade(&token);
    let req = tables.require::<Token>();
    let mut w = tables.create::<Token>().unwrap();
    w.upsert(3, Item(token)).unwrap();
    let reader = tables.prepare().unwrap().reader(&req).unwrap();
    let mut s = reader.subscribe(cap(1)).unwrap();
    drop(w);
    let owned = reader.with_entry(&3, |v| v.unwrap().0.clone()).unwrap();
    assert!(Arc::ptr_eq(&owned, &weak.upgrade().unwrap()));
    drop((owned, reader));
    assert_eq!(s.resync(|k, _| assert_eq!(*k, 3)), Ok(1));
    assert!(weak.upgrade().is_some());
    drop(s);
    assert!(weak.upgrade().is_none());
}

#[test]
fn partial_and_simultaneous_overflow_independent_acknowledgements() {
    run(async {
        let (mut w, r) = setup();
        let mut slots = [1, 1, 4].map(|n| r.subscribe(cap(n)).unwrap());
        for s in &mut slots {
            assert!(matches!(
                s.next().await.unwrap(),
                SubscriptionUpdate::ResyncRequired
            ));
            assert_eq!(s.resync(|_, _| panic!()), Ok(0));
        }
        let result = w
            .apply_batch(vec![
                Mutation::Insert(1, 1),
                Mutation::Insert(1, 2),
                Mutation::Upsert(1, 3),
                Mutation::Remove(1),
                Mutation::Remove(1),
                Mutation::Upsert(2, 4),
            ])
            .unwrap();
        assert_eq!(
            result,
            vec![
                Outcome::Inserted,
                Outcome::Rejected(WriteError::AlreadyExists(2)),
                Outcome::Upserted(Some(1)),
                Outcome::Removed(3),
                Outcome::MissingRemove,
                Outcome::Upserted(None)
            ]
        );
        changes(slots[2].next().await.unwrap(), 4, &[1, 2]);
        for s in &mut slots[..2] {
            for _ in 0..2 {
                assert!(matches!(
                    s.next().await.unwrap(),
                    SubscriptionUpdate::ResyncRequired
                ));
            }
        }
        assert_eq!(slots[0].resync(|k, v| assert_eq!((*k, *v), (2, 4))), Ok(4));
        w.upsert(3, 5).unwrap();
        changes(slots[0].next().await.unwrap(), 5, &[3]);
        assert!(matches!(
            slots[1].next().await.unwrap(),
            SubscriptionUpdate::ResyncRequired
        ));
        assert_eq!(slots[1].resync(|_, _| {}), Ok(5));
        changes(slots[2].next().await.unwrap(), 5, &[3]);
    });
}

#[test]
fn differential_single_batch_hot_reject_overflow_resync_close() {
    run(async {
        let (mut w, r) = setup();
        let (mut old, rr) = share_table(Table::<Rows>::new());
        let (mut a, mut b) = (r.subscribe(cap(4)).unwrap(), rr.subscribe(cap(4)).unwrap());
        let mut model = BTreeMap::new();
        let mut v = 0;
        let mut overflow = 0;
        for i in 0..1000u32 {
            if i % 7 == 0 {
                let mut now = BTreeMap::new();
                let mut prior = BTreeMap::new();
                assert_eq!(
                    a.resync(|k, x| {
                        now.insert(*k, *x);
                    }),
                    Ok(v)
                );
                assert_eq!(
                    b.resync(|k, x| {
                        prior.insert(*k, *x);
                    }),
                    Ok(v)
                );
                assert_eq!(now, prior);
                assert_eq!(now, model);
            }
            let key = (i * 7) % 31;
            let value = u64::from(i);
            assert_eq!(w.upsert(key, value), old.upsert(key, value));
            model.insert(key, value);
            v += 1;
            let n = if i % 11 == 0 { 7 } else { 2 };
            let ops = || {
                let mut batch = vec![Mutation::Insert(key, value + 1), Mutation::Remove(100)];
                batch.extend((0..n).map(|j| Mutation::Upsert((key + j) % 31, value + 2)));
                batch.push(Mutation::Remove(key));
                batch
            };
            assert_eq!(w.apply_batch(ops()), old.apply_batch(ops()));
            for j in 0..n {
                model.insert((key + j) % 31, value + 2);
            }
            model.remove(&key);
            v += u64::from(n) + 1;
            assert_eq!(r.version(), Ok(v));
            assert_eq!(r.version(), rr.version());
            let (x, y) = (a.next().await.unwrap(), b.next().await.unwrap());
            if n > 4 {
                assert!(matches!(
                    (x, y),
                    (
                        SubscriptionUpdate::ResyncRequired,
                        SubscriptionUpdate::ResyncRequired
                    )
                ));
                overflow += 1;
                let mut actual = BTreeMap::new();
                assert_eq!(
                    a.resync(|k, v| {
                        actual.insert(*k, *v);
                    }),
                    Ok(v)
                );
                assert_eq!(actual, model);
                assert_eq!(b.resync(|_, _| {}), Ok(v));
            } else {
                changes(x, v, &[key, (key + 1) % 31]);
                changes(y, v, &[key, (key + 1) % 31]);
            }
            if i % 100 == 99 {
                println!(
                    "iterations={} version={v} overflow={overflow} rows={}",
                    i + 1,
                    model.len()
                );
            }
        }
        drop((old, w));
        assert!(matches!(
            a.next().await.unwrap(),
            SubscriptionUpdate::Closed
        ));
        assert!(matches!(
            b.next().await.unwrap(),
            SubscriptionUpdate::Closed
        ));
    });
}

struct WakeFlag(AtomicBool);
impl Wake for WakeFlag {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}
#[test]
fn actual_wake_cancel_and_writer_drop() {
    let (mut w, r) = setup();
    let mut sub = r.subscribe(cap(2)).unwrap();
    sub.resync(|_, _| {}).unwrap();
    let flag = Arc::new(WakeFlag(AtomicBool::new(false)));
    let waker = Waker::from(flag.clone());
    let mut cx = Context::from_waker(&waker);
    {
        let mut future = std::pin::pin!(sub.next());
        assert!(future.as_mut().poll(&mut cx).is_pending());
        w = thread::spawn(move || {
            w.upsert(1, 42).unwrap();
            w
        })
        .join()
        .unwrap();
        assert!(flag.0.swap(false, Ordering::SeqCst));
    }
    let Poll::Ready(Ok(u)) = std::pin::pin!(sub.next()).poll(&mut cx) else {
        panic!()
    };
    changes(u, 1, &[1]);
    let mut f = std::pin::pin!(sub.next());
    assert!(f.as_mut().poll(&mut cx).is_pending());
    thread::spawn(move || drop(w)).join().unwrap();
    assert!(flag.0.load(Ordering::SeqCst));
    assert!(matches!(
        f.as_mut().poll(&mut cx),
        Poll::Ready(Ok(SubscriptionUpdate::Closed))
    ));
}

#[test]
fn racing_batch_read_resync_and_drop() {
    let (mut w, r) = setup();
    let start = Barrier::new(6);
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let mut sub = r.subscribe(cap(16)).unwrap();
                start.wait();
                for _ in 0..1000 {
                    let mut snapshot = vec![];
                    let v = sub.resync(|_, n| snapshot.push(*n)).unwrap();
                    assert_eq!(v % 16, 0);
                    assert!(snapshot.iter().all(|n| *n == v / 16));
                    assert_eq!(snapshot.len(), if v == 0 { 0 } else { 16 });
                    let mut rows = vec![];
                    let v = r.with_all(|_, n| rows.push(*n)).unwrap();
                    assert!(rows.iter().all(|n| *n == v / 16));
                }
            });
        }
        scope.spawn(|| {
            start.wait();
            for _ in 0..3000 {
                drop(r.subscribe(cap(2)).unwrap());
            }
        });
        start.wait();
        for i in 1..=2000 {
            w.apply_batch((0..16).map(|k| Mutation::Upsert(k, i)).collect())
                .unwrap();
        }
    });
    assert_eq!(r.version(), Ok(32000));
}
