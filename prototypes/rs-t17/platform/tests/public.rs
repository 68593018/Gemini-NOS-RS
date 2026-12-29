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
