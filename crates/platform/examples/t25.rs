//! Synthetic business task on the caller's runtime. No production model involved.
use nos_platform::{
    config::tables::*,
    data::{SubscriptionUpdate::*, TableSpec},
};
use std::{collections::HashMap, num::NonZeroUsize};
struct Ports;
impl TableSpec for Ports {
    type Key = u32;
    type Entry = u32;
    const NAME: &'static str = "demo";
}
async fn business(
    mut sub: ConfigSubscription<Ports>,
    table: ConfigTable<Ports>,
    done: tokio::sync::mpsc::Sender<()>,
) -> Result<(), ConfigError> {
    let mut cache = HashMap::new();
    loop {
        match sub.next().await? {
            ResyncRequired => {
                let mut next = HashMap::new();
                let v = sub.resync(|k, value| {
                    next.insert(*k, *value);
                    Ok(())
                })?;
                cache = next;
                println!("sync {v}");
            }
            Changes { keys, version } => {
                for k in keys {
                    if let Some(value) = table.with_entry(&k, |v| v.copied())? {
                        cache.insert(k, value);
                    } else {
                        cache.remove(&k);
                    }
                }
                println!("delta {version}");
            }
            Closed => return Ok(()),
        }
        done.send(()).await.unwrap();
    }
}
async fn demo(fault: bool) {
    let mut builder = ConfigTables::default();
    let token = builder
        .register::<Ports, _>(HashMap::new(), |_, _| Ok(()))
        .unwrap();
    let mut center = builder.freeze().unwrap();
    center
        .add_validator(|_| {
            assert!(!FAIL.get(), "injected validator failure");
            Ok(())
        })
        .unwrap();
    let t = center.table(&token).unwrap();
    let (done, mut ack) = tokio::sync::mpsc::channel(1);
    let job = tokio::spawn(business(
        t.subscribe(NonZeroUsize::MIN).unwrap(),
        center.table(&token).unwrap(),
        done,
    ));
    ack.recv().await.unwrap();
    let set = |k, value| {
        let mut tx = center.begin();
        tx.edit(&t, k, value).unwrap();
        center.commit(&mut tx)
    };
    set(1, Some(1)).unwrap();
    ack.recv().await.unwrap();
    // No yield between commits on CurrentThread.
    set(1, Some(2)).unwrap();
    set(1, Some(3)).unwrap();
    ack.recv().await.unwrap();
    set(1, None).unwrap();
    ack.recv().await.unwrap();
    set(2, Some(2)).unwrap();
    set(3, Some(3)).unwrap();
    ack.recv().await.unwrap();
    if fault {
        FAIL.set(true);
        assert_eq!(set(4, Some(4)), Err(ConfigError::Panicked));
    }
    drop(center);
    let result = job.await.unwrap();
    assert_eq!(
        result,
        if fault {
            Err(ConfigError::Unavailable)
        } else {
            Ok(())
        }
    );
    println!("exit {result:?}");
}
thread_local! {static FAIL:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
fn main() {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            demo(false).await;
            demo(true).await;
        })
}
