//! Synthetic cold start with a tuple key and two independent backends.
use nos_platform::{
    config::tables::*,
    data::{SubscriptionUpdate::*, TableSpec},
};
use std::{
    collections::{BTreeMap, HashMap},
    num::NonZeroUsize,
    path::Path,
};
struct Port;
struct Binding;
impl TableSpec for Port {
    type Key = (u32, u32);
    type Entry = String;
    const NAME: &'static str = "example.ports";
}
impl TableSpec for Binding {
    type Key = u32;
    type Entry = (u32, u32);
    const NAME: &'static str = "example.bindings";
}
fn start(path: &Path) -> (ConfigCenter, ConfigTable<Port>, ConfigTable<Binding>) {
    let mut tables = ConfigTables::default();
    tables.history_limits(HistoryLimits {
        records: 16,
        keys: 1024,
    });
    let a = tables
        .register_persistent::<Port, _>(HashMap::new(), |_, _| Ok(()))
        .unwrap();
    let b = tables
        .register_persistent::<Binding, _>(BTreeMap::new(), |_, _| Ok(()))
        .unwrap();
    let c = tables
        .startup(path, |init| {
            let ports = init.table(&a)?;
            let bindings = init.table(&b)?;
            init.add_validator(move |view| {
                view.changed(&bindings, |id| {
                    if let Some(port) = view.with_entry(&bindings, id, |v| v.copied())?
                        && !view.with_entry(&ports, &port, |v| v.is_some())?
                    {
                        return Err(ConfigError::Invalid("missing port"));
                    }
                    Ok(())
                })
            });
            Ok(())
        })
        .unwrap();
    let ports = c.table(&a).unwrap();
    let bindings = c.table(&b).unwrap();
    (c, ports, bindings)
}
async fn run(path: &Path) {
    {
        let (c, ports, bindings) = start(path);
        for id in 1..=3 {
            let mut tx = c.begin();
            tx.edit(&ports, (1, id), Some(format!("eth{id}"))).unwrap();
            tx.edit(&bindings, 10, Some((1, id))).unwrap();
            c.commit(&mut tx).unwrap();
        }
        println!(
            "{:?}",
            c.with_running(|v| Ok((v.history(), v.commit_info(3))))
                .unwrap()
        );
        let mut sub = bindings.subscribe(NonZeroUsize::MIN).unwrap();
        sub.resync(|_, _| Ok(())).unwrap();
        assert_eq!(
            c.rollback(1).unwrap(),
            CommitResult {
                version: 4,
                changed: 3
            }
        );
        assert!(matches!(sub.next().await.unwrap(),Changes{version:4,keys} if keys.contains(&10)));
        assert_eq!(c.save(path).unwrap(), 4);
    }
    let (c, ports, bindings) = start(path);
    assert_eq!(c.with_running(|v| Ok(v.history().records)), Ok(0));
    let mut sub = ports.subscribe(NonZeroUsize::MIN).unwrap();
    assert!(matches!(sub.next().await.unwrap(), ResyncRequired));
    let mut cache = HashMap::new();
    assert_eq!(
        sub.resync(|k, v| {
            cache.insert(*k, v.clone());
            Ok(())
        }),
        Ok(4)
    );
    assert_eq!(cache, HashMap::from([((1, 1), "eth1".to_owned())]));
    assert_eq!(bindings.with_entry(&10, |v| v.copied()), Ok(Some((1, 1))));
    println!("restored version 4 {cache:?}");
}
fn main() {
    let dir = std::env::temp_dir().join(format!("nos-example-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(run(&dir.join("startup")));
    std::fs::remove_dir_all(dir).unwrap();
}
