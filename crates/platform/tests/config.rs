use nos_platform::{
    config::tables::*,
    data::{SubscriptionUpdate as Update, TableSpec},
};
use std::{
    collections::BTreeMap,
    num::NonZeroUsize,
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, Ordering},
    },
};
struct Plan;
impl TableSpec for Plan {
    type Key = u32;
    type Entry = u64;
    const NAME: &'static str = "plan";
}
fn setup() -> (ConfigCenter, ConfigTable<Plan>) {
    let mut b = ConfigTables::default();
    b.history_limits(HistoryLimits {
        records: 4,
        keys: 10,
    });
    let token = b
        .register::<Plan, _>(BTreeMap::from([(1, 1), (2, 1)]), |_, v| {
            if v == Some(&0) { Err("zero") } else { Ok(()) }
        })
        .unwrap();
    let c = b.freeze().unwrap();
    let t = c.table(&token).unwrap();
    (c, t)
}
#[test]
fn initial_candidate_cancel_commit_and_foreign_identity() {
    let (c, t) = setup();
    let (other, _) = setup();
    let mut tx = c.begin();
    tx.edit(&t, 1, Some(2)).unwrap();
    assert_eq!(other.commit(&mut tx), Err(ConfigError::ForeignInstance));
    tx.cancel();
    assert_eq!(t.with_entry(&1, |v| v.copied()), Ok(Some(1)));
    let mut tx = c.begin();
    tx.edit(&t, 1, Some(3)).unwrap();
    assert_eq!(c.commit(&mut tx).unwrap().version, 1);
    assert!(tx.is_empty());
}
#[test]
fn validation_and_conflict_leave_running_and_watch_unchanged() {
    let (c, t) = setup();
    let mut sub = t.subscribe(NonZeroUsize::MIN).unwrap();
    sub.resync(|_, _| Ok(())).unwrap();
    let mut tx = c.begin();
    assert_eq!(tx.edit(&t, 1, Some(0)), Err(ConfigError::Invalid("zero")));
    tx.edit(&t, 1, Some(2)).unwrap();
    let mut other = c.begin();
    other.edit(&t, 1, Some(3)).unwrap();
    c.commit(&mut other).unwrap();
    assert!(matches!(c.commit(&mut tx), Err(ConfigError::Conflict(_))));
    assert_eq!(tx.len(), 1);
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let mut seen = vec![];
            assert!(matches!(
                sub.next_with(|k, v| seen.push((*k, v.copied()))).await,
                Ok(Update::Changes { version: 1, .. })
            ));
            assert_eq!(seen, [(1, Some(3))]);
        });
    assert_eq!(c.with_running(|v| Ok(v.history().records)), Ok(1));
}
#[test]
fn publication_during_validation_rejects_stale_candidate() {
    let (c, t) = setup();
    let gate = Barrier::new(2);
    std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            let mut tx = c.begin();
            tx.update(&t, 1, |old| {
                gate.wait();
                gate.wait();
                Ok(Some(old.unwrap() + 1))
            })
            .unwrap();
            c.commit(&mut tx)
        });
        gate.wait();
        let mut tx = c.begin();
        tx.edit(&t, 1, Some(3)).unwrap();
        c.commit(&mut tx).unwrap();
        gate.wait();
        assert!(matches!(
            first.join().unwrap(),
            Err(ConfigError::Conflict(_))
        ));
    });
}
#[test]
fn concurrent_readers_only_see_complete_revisions() {
    let (c, t) = setup();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for n in 2..1002 {
                let mut tx = c.begin();
                for k in 1..=2 {
                    tx.edit(&t, k, Some(n)).unwrap();
                }
                c.commit(&mut tx).unwrap();
            }
        });
        for _ in 0..1000 {
            c.with_running(|v| {
                v.for_each(&t, |_, value| assert_eq!(*value, v.version() + 1))?;
                Ok(())
            })
            .unwrap();
        }
    });
}
#[test]
fn rollback_revalidates_before_publishing() {
    let (mut c, t) = setup();
    let denied = Arc::new(AtomicBool::new(false));
    let flag = denied.clone();
    c.add_validator(move |_| {
        if flag.load(Ordering::Relaxed) {
            Err(ConfigError::Invalid("policy"))
        } else {
            Ok(())
        }
    })
    .unwrap();
    let mut tx = c.begin();
    tx.edit(&t, 1, Some(9)).unwrap();
    c.commit(&mut tx).unwrap();
    denied.store(true, Ordering::Relaxed);
    assert_eq!(c.rollback(0), Err(ConfigError::Invalid("policy")));
    assert_eq!(t.with_entry(&1, |v| v.copied()), Ok(Some(9)));
}
#[test]
fn latest_cancel_rollback_close_and_release() {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let (c, t) = setup();
            let mut sub = t.subscribe(NonZeroUsize::MIN).unwrap();
            sub.resync(|_, _| Ok(())).unwrap();
            for n in 2..5 {
                let mut tx = c.begin();
                tx.edit(&t, 1, Some(n)).unwrap();
                c.commit(&mut tx).unwrap();
            }
            assert_eq!(c.rollback_previous(Some(3)).unwrap().version, 4);
            drop(c);
            assert!(matches!(
                sub.next().await,
                Ok(Update::Changes { version: 4, .. })
            ));
            assert!(matches!(sub.next().await, Ok(Update::Closed)));
        });
}
#[test]
fn closing_wakes_already_waiting_consumer() {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let (c, t) = setup();
            let mut sub = t.subscribe(NonZeroUsize::MIN).unwrap();
            sub.resync(|_, _| Ok(())).unwrap();
            let job = tokio::spawn(async move { sub.next().await });
            tokio::task::yield_now().await;
            assert!(!job.is_finished());
            drop(c);
            assert!(matches!(job.await.unwrap(), Ok(Update::Closed)));
        });
}
