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

#[tokio::test]
async fn real_change_acknowledgement_recovery_and_closed() {
    let mut b = ConfigTables::default();
    b.history_limits(HistoryLimits {
        records: 2,
        keys: 3,
    });
    let i = nos_interface::register_config(&mut b).unwrap();
    let r = nos_route::register_config(&mut b).unwrap();
    let c = b.freeze().unwrap();
    let interfaces = c.table(&i).unwrap();
    let routes = c.table(&r).unwrap();
    let capacity = std::num::NonZeroUsize::MIN;
    let mut sub = interfaces.subscribe(capacity).unwrap();
    let mut rs = routes.subscribe(capacity).unwrap();
    for init in [
        matches!(sub.next().await, Ok(SubscriptionUpdate::ResyncRequired)),
        matches!(rs.next().await, Ok(SubscriptionUpdate::ResyncRequired)),
    ] {
        assert!(init);
    }
    sub.resync(|_, _| unreachable!()).unwrap();
    rs.resync(|_, _| unreachable!()).unwrap();
    let route = StaticRoute {
        destination: Prefix::new(Ipv4Addr::new(10, 0, 0, 7), 24).unwrap(),
        gateway: Ipv4Addr::new(10, 1, 0, 1),
    };
    let mut tx = c.begin();
    let port = |mtu| {
        Some(Settings {
            mtu: Some(mtu),
            ..Default::default()
        })
    };
    tx.edit(&interfaces, "lan".to_owned(), port(1400)).unwrap();
    tx.edit(&routes, route, Some(())).unwrap();
    let first = c.commit(&mut tx).unwrap();
    assert_eq!(first.changed, 2);
    // Consume and deliberately discard a batch, as after a failed external call.
    assert!(matches!(
        sub.next().await,
        Ok(SubscriptionUpdate::Changes { version: 1, .. })
    ));
    assert!(matches!(
        rs.next().await,
        Ok(SubscriptionUpdate::Changes { version: 1, .. })
    ));
    let mut applied = None;
    assert_eq!(
        sub.resync(|_, v| {
            applied = v.mtu;
            Ok(())
        }),
        Ok(1)
    );
    assert_eq!(applied, Some(1400));
    drop(rs);
    let mut rs = routes.subscribe(capacity).unwrap();
    let mut seen = Vec::new();
    rs.resync(|k, _| {
        seen.push(*k);
        Ok(())
    })
    .unwrap();
    assert_eq!(seen, [route]);
    for mtu in [1410, 1420] {
        tx.edit(&interfaces, "lan".into(), port(mtu)).unwrap();
        c.commit(&mut tx).unwrap();
    }
    assert!(
        matches!(sub.next_with(|k,v|{assert_eq!(k,"lan");assert_eq!(v.unwrap().mtu,Some(1420));}).await,Ok(SubscriptionUpdate::Changes{keys,version:3}) if keys.len()==1)
    );
    assert_eq!(c.rollback(0), Err(ConfigError::HistoryUnavailable));
    tx.edit(&interfaces, "lan".into(), None).unwrap();
    tx.edit(&interfaces, "wan".into(), port(1450)).unwrap();
    tx.edit(&routes, route, None).unwrap();
    assert_eq!(c.commit(&mut tx).unwrap().changed, 3);
    assert!(matches!(
        sub.next().await,
        Ok(SubscriptionUpdate::ResyncRequired)
    ));
    let mut after = Vec::new();
    assert_eq!(
        sub.resync(|k, _| {
            after.push(k.clone());
            Ok(())
        }),
        Ok(4)
    );
    assert_eq!(after, ["wan"]);
    assert!(matches!(
        rs.next_with(|k, v| {
            assert_eq!(*k, route);
            assert!(v.is_none());
        })
        .await,
        Ok(SubscriptionUpdate::Changes { version: 4, .. })
    ));
    drop(c);
    assert!(matches!(sub.next().await, Ok(SubscriptionUpdate::Closed)));
    assert!(matches!(rs.next().await, Ok(SubscriptionUpdate::Closed)));
}
