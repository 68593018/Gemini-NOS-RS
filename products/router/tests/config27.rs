//! No-iteration witness using the same BTreeMap and model types as the product.
use nos_model_interface::{InterfaceConfigTable, Settings};
use nos_model_route::{Prefix, StaticRoute, StaticRouteConfigTable};
use nos_platform::{
    config::tables::*,
    data::{Storage, SubscriptionUpdate},
};
use std::{cell::Cell, collections::BTreeMap, net::Ipv4Addr};

thread_local! {
    static SCANS:Cell<usize>=const{Cell::new(0)};
    static GETS:Cell<usize>=const{Cell::new(0)};
}
struct Counted<K, V>(BTreeMap<K, V>);
impl<K: Ord, V> Storage for Counted<K, V> {
    type Key = K;
    type Entry = V;
    fn get(&self, k: &K) -> Option<&V> {
        GETS.set(GETS.get() + 1);
        self.0.get(k)
    }
    fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        SCANS.set(SCANS.get() + 1);
        self.0.iter()
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn insert(&mut self, k: K, v: V) -> Option<V> {
        self.0.insert(k, v)
    }
    fn remove(&mut self, k: &K) -> Option<V> {
        self.0.remove(k)
    }
}
#[test]
#[ignore = "explicit Release matrix"]
fn real_million_incremental() {
    let route = |i: u32| StaticRoute {
        destination: Prefix::new(Ipv4Addr::from(i), 32).unwrap(),
        gateway: Ipv4Addr::new(10, 0, 0, 1),
    };
    let mut b = ConfigTables::default();
    b.history_limits(HistoryLimits {
        records: 128,
        keys: 10000,
    });
    let i = b
        .register::<InterfaceConfigTable, _>(
            Counted(
                (0..1000000)
                    .map(|i| (format!("e{i}"), Settings::default()))
                    .collect(),
            ),
            |k, s| InterfaceConfigTable::check(k, s),
        )
        .unwrap();
    let r = b
        .register::<StaticRouteConfigTable, _>(
            Counted((0..1000000).map(|i| (route(i), ())).collect()),
            StaticRouteConfigTable::check,
        )
        .unwrap();
    let mut c = b.freeze().unwrap();
    let port = c.table(&i).unwrap();
    let routes = c.table(&r).unwrap();
    let t = c.table(&i).unwrap();
    let u = c.table(&r).unwrap();
    c.add_validator(move |v| {
        assert_eq!(v.len(&t)?, 1000000);
        assert!(matches!(v.len(&u)?, 999999 | 1000000));
        Ok(())
    })
    .unwrap();
    let mut sub = port.subscribe(1.try_into().unwrap()).unwrap();
    sub.resync(|_, _| Ok(())).unwrap();
    SCANS.set(0);
    GETS.set(0);
    let mut tx = c.begin();
    assert!(tx.is_empty());
    assert_eq!(GETS.get(), 0);
    tx.update(&port, "e17".into(), |s| {
        let mut s = s.unwrap();
        s.mtu = Some(1490);
        Ok(Some(s))
    })
    .unwrap();
    assert_eq!(GETS.get(), 1);
    assert_eq!(c.commit(&mut tx).unwrap().changed, 1);
    tx.edit(&routes, route(17), None).unwrap();
    assert_eq!(c.commit(&mut tx).unwrap().changed, 1);
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let mut visited = 0;
            assert!(matches!(
                sub.next_with(|k, v| {
                    visited += 1;
                    assert_eq!(k, "e17");
                    assert_eq!(v.unwrap().mtu, Some(1490));
                })
                .await,
                Ok(SubscriptionUpdate::Changes { version: 1, .. })
            ));
            assert_eq!(visited, 1);
        });
    assert_eq!(c.rollback(0).unwrap().changed, 2);
    assert_eq!(SCANS.get(), 0);
    assert!(GETS.get() < 32);
    println!(
        "rows=2000000 begin_get=0 candidate_get=1 scans={} gets={}",
        SCANS.get(),
        GETS.get()
    );
}
