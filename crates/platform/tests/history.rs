//! Public API checks, including models with non-identity fields.
use nos_platform::{
    config::{StartupError, tables::*},
    data::{SubscriptionUpdate, TableSpec},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    num::NonZeroUsize,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Value(u32, u32);
impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
struct Items;
impl TableSpec for Items {
    type Key = (u32, u32);
    type Entry = Value;
    const NAME: &'static str = "test.items";
}
fn file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("t26-public-{name}-{}", std::process::id()))
}
#[test]
fn actual_preimage_and_rule_recheck() {
    let mut b = ConfigTables::default();
    b.history_limits(HistoryLimits {
        records: 8,
        keys: 8,
    });
    let r = b
        .register::<Items, _>(HashMap::new(), |_, _| Ok(()))
        .unwrap();
    let mut c = b.freeze().unwrap();
    let reject = Arc::new(AtomicBool::new(false));
    let flag = reject.clone();
    let check = c.table(&r).unwrap();
    c.add_validator(move |view| {
        view.changed(&check, |k| {
            if flag.load(Ordering::Relaxed)
                && view.with_entry(&check, k, |v| v.is_some_and(|x| x.1 == 100))?
            {
                return Err(ConfigError::Invalid("retired"));
            }
            Ok(())
        })
    })
    .unwrap();
    let t = c.table(&r).unwrap();
    let tx = |x, y| {
        let mut tx = c.begin();
        tx.edit(&t, (1, 1), Some(Value(x, y))).unwrap();
        tx
    };
    c.commit(&mut tx(1, 10)).unwrap();
    let mut stale = tx(3, 30);
    c.commit(&mut tx(2, 20)).unwrap();
    c.commit(&mut tx(1, 100)).unwrap();
    c.commit(&mut stale).unwrap();
    let value = || {
        c.with_running(|v| {
            Ok((
                v.history(),
                v.with_entry(&t, &(1, 1), |row| row.unwrap().1)?,
            ))
        })
        .unwrap()
    };
    let before = value();
    assert_eq!(before.1, 30);
    reject.store(true, Ordering::Relaxed);
    assert_eq!(c.rollback(3), Err(ConfigError::Invalid("retired")));
    assert_eq!(value(), before);
    reject.store(false, Ordering::Relaxed);
    assert_eq!(c.rollback(3).unwrap().version, 5);
    assert_eq!(value().1, 100);
    assert_eq!(c.rollback(4).unwrap().version, 6);
    assert_eq!(value().1, 30);
    assert!(matches!(
        c.save(&file("no-codec")),
        Err(StartupError::Invalid(_))
    ));
}
#[test]
fn evicted_values_are_released() {
    struct Blobs;
    impl TableSpec for Blobs {
        type Key = u32;
        type Entry = Arc<Vec<u8>>;
        const NAME: &'static str = "blobs";
    }
    let mut b = ConfigTables::default();
    b.history_limits(HistoryLimits {
        records: 1024,
        keys: 2,
    });
    let r = b
        .register::<Blobs, _>(HashMap::new(), |_, _| Ok(()))
        .unwrap();
    let c = b.freeze().unwrap();
    let t = c.table(&r).unwrap();
    let mut weak = std::collections::VecDeque::new();
    for i in 0..10000 {
        let data = Arc::new(vec![(i % 251) as u8; 4096]);
        weak.push_back(Arc::downgrade(&data));
        let mut tx = c.begin();
        tx.edit(&t, 1, Some(data)).unwrap();
        c.commit(&mut tx).unwrap();
        if weak.len() > 3 {
            assert!(weak.pop_front().unwrap().upgrade().is_none());
            assert_eq!(c.with_running(|v| Ok(v.history().keys)), Ok(2));
        }
    }
    drop((t, c));
    assert!(weak.iter().all(|v| v.upgrade().is_none()));
}
#[test]
fn startup_is_exclusive_and_save_is_silent() {
    let p = file("exclusive");
    let builder = || {
        let mut b = ConfigTables::default();
        let token = b
            .register_persistent::<Items, _>(HashMap::new(), |_, _| Ok(()))
            .unwrap();
        (b, token)
    };
    let (b, r) = builder();
    let c = b
        .startup(&p, |init| {
            let t = init.table(&r)?;
            assert_eq!(t.with_entry(&(1, 1), |_| ()), Err(ConfigError::Unavailable));
            assert!(matches!(
                t.subscribe(NonZeroUsize::MIN),
                Err(ConfigError::Unavailable)
            ));
            Ok(())
        })
        .unwrap();
    let t = c.table(&r).unwrap();
    let mut sub = t.subscribe(NonZeroUsize::MIN).unwrap();
    sub.resync(|_, _| Ok(())).unwrap();
    let mut tx = c.begin();
    tx.edit(&t, (2, 2), Some(Value(2, 2))).unwrap();
    assert_eq!(c.save(&p).unwrap(), 0);
    assert_eq!(tx.len(), 1);
    assert_eq!(c.commit(&mut tx).unwrap().version, 1);
    assert_eq!(c.save(&p).unwrap(), 1);
    assert_eq!(c.with_running(|v| Ok(v.history().records)), Ok(0));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    rt.block_on(async{
        assert!(matches!(sub.next().await.unwrap(),SubscriptionUpdate::Changes{version:1,keys} if keys.len()==1));
        c.save(&p).unwrap();
        assert!(tokio::time::timeout(std::time::Duration::from_millis(10),sub.next()).await.is_err());
    });
    drop((sub, c, t));
    let (b, r) = builder();
    let mut leaked = None;
    let bad = b.startup(&p, |init| {
        leaked = Some(init.table(&r)?);
        init.add_validator(|_| Err(ConfigError::Invalid("startup rule")));
        Ok(())
    });
    assert!(matches!(
        bad,
        Err(StartupError::Invalid(ConfigError::Invalid("startup rule")))
    ));
    assert_eq!(
        leaked.unwrap().with_entry(&(2, 2), |_| ()),
        Err(ConfigError::Unavailable)
    );
    let (b, r) = builder();
    let fresh = b.startup(&p, |_| Ok(())).unwrap();
    assert_eq!(
        fresh
            .table(&r)
            .unwrap()
            .with_entry(&(2, 2), |x| x.unwrap().1),
        Ok(2)
    );
    std::fs::remove_file(p).unwrap();
}

#[test]
fn no_nested_disk_operations() {
    let outer = ConfigTables::default().freeze().unwrap();
    outer
        .with_running(|_| {
            let path = file("reentrant");
            assert!(matches!(
                ConfigTables::default().startup(&path, |_| Ok(())),
                Err(StartupError::Invalid(ConfigError::Reentrant))
            ));
            assert!(matches!(
                outer.save(&path),
                Err(StartupError::Invalid(ConfigError::Reentrant))
            ));
            Ok(())
        })
        .unwrap();
}
