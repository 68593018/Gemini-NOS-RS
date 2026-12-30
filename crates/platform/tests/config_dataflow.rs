use nos_platform::config::tables::ConfigTables;
use nos_platform::data::{SubscriptionUpdate, Table, TableSpec, share_table};
use std::num::NonZeroUsize;

struct Desired;
impl TableSpec for Desired {
    type Key = u32;
    type Entry = u32;
    const NAME: &'static str = "desired";
}
struct Observed;
impl TableSpec for Observed {
    type Key = u32;
    type Entry = (u64, u32);
    const NAME: &'static str = "observed";
}

#[test]
fn successful_commit_precedes_business_and_public_state() {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .build()
        .unwrap()
        .block_on(async {
            let mut b = ConfigTables::default();
            let r = b
                .register::<Desired, _>(std::collections::BTreeMap::from([(1, 3)]), |_, _| Ok(()))
                .unwrap();
            let c = b.freeze().unwrap();
            let t = c.table(&r).unwrap();
            let mut configs = t.subscribe(NonZeroUsize::MIN).unwrap();
            assert_eq!(configs.resync(|_, _| Ok(())).unwrap(), 0);
            let (mut writer, reader) = share_table(Table::<Observed>::new());
            let mut states = reader.subscribe(NonZeroUsize::MIN).unwrap();
            states.resync(|_, _| unreachable!()).unwrap();
            let (release, wait) = tokio::sync::oneshot::channel();
            let worker = tokio::spawn(async move {
                let mut n = 0;
                let SubscriptionUpdate::Changes { version, .. } =
                    configs.next_with(|_, v| n = *v.unwrap()).await.unwrap()
                else {
                    panic!()
                };
                wait.await.unwrap();
                let calculated = n * 2;
                writer.insert(1, (version, calculated)).unwrap();
            });
            let mut tx = c.begin();
            tx.edit(&t, 1, Some(9)).unwrap();
            assert_eq!(c.commit(&mut tx).unwrap().version, 1);
            assert_eq!(reader.len(), Ok(0));
            release.send(()).unwrap();
            let SubscriptionUpdate::Changes { version, keys } = states.next().await.unwrap() else {
                panic!()
            };
            assert_eq!(version, 1);
            assert_eq!(keys, [1].into());
            assert_eq!(reader.with_entry(&1, |v| v.copied()), Ok(Some((1, 18))));
            worker.await.unwrap();
            assert!(matches!(
                states.next().await,
                Ok(SubscriptionUpdate::Closed)
            ));
        });
}
