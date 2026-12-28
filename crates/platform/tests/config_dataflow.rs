use nos_platform::config::{Config, Validate};
use nos_platform::data::{SubscriptionUpdate, Table, TableSpec, share_table};
use std::num::NonZeroUsize;

#[derive(Clone)]
struct Desired(u32);
impl Validate for Desired {
    type Error = ();
    fn validate(&self) -> Result<(), ()> {
        Ok(())
    }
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
            let c = Config::new(Desired(3)).unwrap();
            let mut configs = c.subscribe();
            assert_eq!(configs.next().await.unwrap().version(), 0);
            let (mut writer, reader) = share_table(Table::<Observed>::new());
            let mut states = reader.subscribe(NonZeroUsize::MIN).unwrap();
            states.resync(|_, _| unreachable!()).unwrap();
            let (release, wait) = tokio::sync::oneshot::channel();
            let worker = tokio::spawn(async move {
                let snapshot = configs.next().await.unwrap();
                wait.await.unwrap();
                let calculated = snapshot.value().0 * 2;
                writer.insert(1, (snapshot.version(), calculated)).unwrap();
            });
            let mut tx = c.begin();
            tx.edit().0 = 9;
            assert_eq!(c.commit(tx).unwrap().version(), 1);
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
