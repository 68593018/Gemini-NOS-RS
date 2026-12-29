use lab_platform::{
    core::{Storage, SubscriptionUpdate::*, TableSpec, WriteHandle},
    data::*,
};
use std::{collections::HashMap, sync::Arc};

struct Ports;
struct Other;
struct Private;
macro_rules! spec {
    ($table:ty,$name:expr) => {
        impl TableSpec for $table {
            type Key = u32;
            type Entry = u64;
            const NAME: &'static str = $name;
        }
    };
}
spec!(Ports, "ports");
spec!(Other, "ports");
spec!(Private, "internal");

#[test]
fn unique_writer_name_conflict_and_missing() {
    let mut d = Tables::default();
    let writer = d.create_with::<Ports, _>(HashMap::new()).unwrap();
    assert!(matches!(
        d.create_ordered::<Ports>(),
        Err(Error::Duplicate("ports"))
    ));
    assert!(matches!(
        d.create_ordered::<Other>(),
        Err(Error::NameConflict("ports"))
    ));
    drop(writer);
    assert!(matches!(
        d.create_with::<Ports, _>(HashMap::new()),
        Err(Error::Duplicate("ports"))
    ));
    d.require::<Other>();
    assert!(matches!(d.prepare(), Err(Error::NameConflict("ports"))));
    let mut d = Tables::default();
    let private = HashMap::from([(1u32, 3u64)]);
    d.require::<Private>();
    assert!(matches!(d.prepare(), Err(Error::Missing("internal"))));
    assert_eq!(private[&1], 3);
}

#[test]
fn same_spec_independent_instances() {
    let create = |v| {
        let mut d = Tables::default();
        let ticket = d.require::<Ports>();
        let mut w = d.create_with::<Ports, _>(HashMap::new()).unwrap();
        w.upsert(1, v).unwrap();
        (d.prepare().unwrap(), ticket, w)
    };
    let (a, first, mut w) = create(4);
    let (b, second, _) = create(9);
    assert!(matches!(a.reader(&second), Err(Error::WrongInstance)));
    let r = a.reader(&first).unwrap();
    drop(a);
    w.upsert(1, 5).unwrap();
    assert_eq!(r.get(&1), Ok(Some(5)));
    assert_eq!(b.reader(&second).unwrap().get(&1), Ok(Some(9)));
}

#[test]
fn capabilities() {
    let mut d = Tables::default();
    d.require_ordered::<Ports>();
    let _w = d.create_with::<Ports, _>(HashMap::new()).unwrap();
    assert!(matches!(d.prepare(), Err(Error::Unordered("ports"))));
    let mut d = Tables::default();
    let mut w = d.create_ordered::<Ports>().unwrap();
    let exact = d.require::<Ports>();
    let req = d.require_ordered::<Ports>();
    let prepared = d.prepare().unwrap();
    for k in [5, 2, 9, 1] {
        w.upsert(k, k as u64).unwrap();
    }
    let mut keys = vec![];
    let version = prepared
        .ordered(&req)
        .unwrap()
        .ascending(|k, _| keys.push(*k))
        .unwrap();
    assert_eq!(keys, [1, 2, 5, 9]);
    assert_eq!(version, 4);
    assert_eq!(prepared.reader(&exact).unwrap().get(&2), Ok(Some(2)));
}

async fn exercise<B: Storage<Key = u32, Entry = u64>>(
    mut writer: WriteHandle<Ports, B>,
    r: Reader<Ports>,
) {
    let mut slow = r.subscribe(1.try_into().unwrap()).unwrap();
    let mut fast = r.subscribe(4.try_into().unwrap()).unwrap();
    assert!(matches!(slow.next().await, Ok(ResyncRequired)));
    for s in [&mut slow, &mut fast] {
        assert_eq!(s.resync(&mut |_, _| {}).unwrap(), 0);
    }
    writer.upsert(3, 9).unwrap();
    writer.upsert(5, 8).unwrap();
    assert!(matches!(slow.next().await, Ok(ResyncRequired)));
    assert!(matches!(fast.next().await,Ok(Changes{keys,version:2}) if keys.len()==2));
    let mut snapshot = HashMap::new();
    assert_eq!(
        slow.resync(&mut |k, v| {
            snapshot.insert(*k, *v);
        })
        .unwrap(),
        2
    );
    assert_eq!(snapshot, HashMap::from([(3, 9), (5, 8)]));
    writer.remove(&3).unwrap();
    drop(writer);
    assert!(matches!(slow.next().await,Ok(Changes{keys,version:3}) if keys.contains(&3)));
    assert!(matches!(slow.next().await, Ok(Closed)));
    assert_eq!(r.get(&3), Ok(None));
    assert_eq!(r.get(&5), Ok(Some(8)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backend_independent_updates() {
    let mut d = Tables::default();
    let req = d.require::<Ports>();
    let w = d.create_ordered::<Ports>().unwrap();
    exercise(w, d.prepare().unwrap().reader(&req).unwrap()).await;
    let mut d = Tables::default();
    let req = d.require::<Ports>();
    let w = d.create_with::<Ports, _>(HashMap::new()).unwrap();
    exercise(w, d.prepare().unwrap().reader(&req).unwrap()).await;
}

#[test]
fn init_failure_releases_entries() {
    struct Probe;
    impl TableSpec for Probe {
        type Key = u32;
        type Entry = Arc<()>;
        const NAME: &'static str = "probe";
    }
    let marker = Arc::new(());
    let init = || -> Result<Prepared, Error> {
        let mut d = Tables::default();
        let mut w = d.create_with::<Probe, _>(HashMap::new())?;
        w.upsert(1, marker.clone()).unwrap();
        d.require::<Ports>();
        assert_eq!(Arc::strong_count(&marker), 2);
        d.prepare()
    };
    assert!(matches!(init(), Err(Error::Missing("ports"))));
    assert_eq!(Arc::strong_count(&marker), 1);
}

#[test]
fn cursor_after_deleted_key() {
    let mut d = Tables::default();
    let req = d.require_ordered::<Ports>();
    let mut w = d.create_ordered::<Ports>().unwrap();
    for k in 0..10000 {
        w.upsert(k, k.into()).unwrap();
    }
    let r = d.prepare().unwrap().ordered(&req).unwrap();
    let n = 3.try_into().unwrap();
    let keys = r.page(Some(&9992), n, |k, _| *k).unwrap();
    assert_eq!(keys, [9993, 9994, 9995]);
    let last = keys.last().unwrap();
    assert_eq!(r.seek(last), Ok(Some(9995)));
    w.remove(last).unwrap();
    assert_eq!(r.next(last), Ok(Some(9996)));
    assert_eq!(
        r.page(Some(last), n, |k, _| *k).unwrap(),
        [9996, 9997, 9998]
    );
    assert_eq!(r.next(&9999), Ok(None));
    use std::ops::Bound::*;
    assert_eq!(
        r.range(Included(&5), Excluded(&7), n, |_, v| *v).unwrap(),
        [5, 6]
    );
}

#[test]
fn borrowed_non_clone() {
    struct Row(String);
    struct Names;
    impl TableSpec for Names {
        type Key = u32;
        type Entry = Row;
        const NAME: &'static str = "names";
    }
    let mut d = Tables::default();
    let req = d.require::<Names>();
    let mut w = d.create_with::<Names, _>(HashMap::new()).unwrap();
    let r = d.prepare().unwrap().reader(&req).unwrap();
    w.upsert(1, Row("eth0".into())).unwrap();
    let len = r.with_entry(&1, |v| v.unwrap().0.len()).unwrap();
    w.remove(&1).unwrap();
    assert_eq!(len, 4);
    assert!(r.with_entry(&1, |v| v.is_none()).unwrap());
}

#[tokio::test]
async fn cancel_wait_and_close() {
    use tokio::time::{Duration, timeout};
    let mut d = Tables::default();
    let req = d.require::<Ports>();
    let mut w = d.create_ordered::<Ports>().unwrap();
    let r = d.prepare().unwrap().reader(&req).unwrap();
    let mut sub = r.subscribe(1.try_into().unwrap()).unwrap();
    sub.resync(&mut |_, _| {}).unwrap();
    assert!(timeout(Duration::from_millis(5), sub.next()).await.is_err());
    w.upsert(1, 2).unwrap();
    w.upsert(1, 3).unwrap();
    assert!(matches!(sub.next().await,Ok(Changes{keys,version:2}) if keys.len()==1));
    drop(sub);
    let mut sub = r.subscribe(1.try_into().unwrap()).unwrap();
    assert_eq!(sub.resync(&mut |_, _| {}), Ok(2));
    let wait = tokio::spawn(async move { sub.next().await });
    tokio::task::yield_now().await;
    drop(w);
    assert!(matches!(
        timeout(Duration::from_secs(1), wait).await,
        Ok(Ok(Ok(Closed)))
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_resync_covers_every_version() {
    use tokio::time::{Duration, timeout};
    let mut d = Tables::default();
    let req = d.require::<Ports>();
    let mut writer = d.create_with::<Ports, _>(HashMap::new()).unwrap();
    let reader = d.prepare().unwrap().reader(&req).unwrap();
    let mut sub = reader.subscribe(3.try_into().unwrap()).unwrap();
    assert_eq!(sub.resync(&mut |_, _| {}), Ok(0));
    for i in 1..=4 {
        writer.upsert(i, i.into()).unwrap();
    }
    for _ in 0..2 {
        assert!(matches!(sub.next().await, Ok(ResyncRequired)));
    }
    let producer = tokio::spawn(async move {
        for i in 5..=20000 {
            writer.upsert(i % 32, i.into()).unwrap();
            if i % 17 == 0 {
                tokio::task::yield_now().await;
            }
        }
    });
    timeout(Duration::from_secs(5), async {
        let mut last = 0;
        loop {
            match sub.next().await.unwrap() {
                ResyncRequired => {
                    let mut max = 0;
                    let version = sub
                        .resync(&mut |k, v| {
                            assert_eq!(u64::from(*k), v % 32);
                            max = max.max(*v);
                        })
                        .unwrap();
                    assert_eq!(version, max);
                    assert!(version > last);
                    last = version;
                }
                Changes { keys, version } => {
                    assert!(version > last && version - last <= 3);
                    for i in last + 1..=version {
                        assert!(keys.contains(&((i % 32) as u32)));
                    }
                    last = version;
                }
                Closed => break,
            }
        }
        assert_eq!(last, 20000);
    })
    .await
    .unwrap();
    producer.await.unwrap();
}

// Run an identical deterministic write/delete trace against M1 and the
// prototype. Sample at different intervals to cross the overflow threshold.
#[tokio::test]
async fn subscription_matches_m1() {
    use nos_platform::data as m1;
    let (mut original, direct) = m1::share_table(m1::Table::<Ports>::new());
    let mut d = Tables::default();
    let req = d.require::<Ports>();
    let mut writer = d.create_ordered::<Ports>().unwrap();
    let r = d.prepare().unwrap().reader(&req).unwrap();
    let capacity = 4.try_into().unwrap();
    let mut a = direct.subscribe(capacity).unwrap();
    let mut b = r.subscribe(capacity).unwrap();
    let mut overflows = 0;
    let mut changes = 0;
    for round in 0..300u32 {
        if round > 0 {
            for i in 0..=round % 8 {
                let key = (round + i) % 11;
                let value = u64::from(round * 10 + i);
                assert_eq!(original.upsert(key, value), writer.upsert(key, value));
                if i % 3 == 0 {
                    assert_eq!(original.remove(&key), writer.remove(&key));
                    assert_eq!(original.remove(&key), writer.remove(&key));
                }
            }
        }
        match (a.next().await.unwrap(), b.next().await.unwrap()) {
            (
                Changes { keys, version },
                Changes {
                    keys: other,
                    version: v,
                },
            ) => {
                assert_eq!((keys, version), (other, v));
                changes += 1;
            }
            (ResyncRequired, ResyncRequired) => {
                let mut left = HashMap::new();
                let mut right = HashMap::new();
                let va = a
                    .resync(|k, v| {
                        left.insert(*k, *v);
                    })
                    .unwrap();
                let vb = b
                    .resync(&mut |k, v| {
                        right.insert(*k, *v);
                    })
                    .unwrap();
                assert_eq!((left, va), (right, vb));
                overflows += 1;
            }
            pair => panic!("update mismatch {pair:?}"),
        }
    }
    assert!(overflows > 1 && changes > 0);
    drop((original, writer));
    assert!(matches!(
        (a.next().await, b.next().await),
        (Ok(Closed), Ok(Closed))
    ));
}
