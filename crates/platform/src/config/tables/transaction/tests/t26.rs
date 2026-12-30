use super::*;
use crate::config::{
    StartupError,
    persistence::{self, Stage},
};
use std::{
    fs, io,
    num::NonZeroUsize,
    path::{Path, PathBuf},
};
struct Pair {
    c: ConfigCenter,
    a: ConfigTable<A>,
    b: ConfigTable<B>,
}
impl Pair {
    fn edit(&self, value: Option<u64>) -> Candidate {
        let mut tx = self.c.begin();
        for i in 1..=2 {
            tx.edit(&self.a, i, value).unwrap();
            tx.edit(&self.b, i, value).unwrap();
        }
        tx
    }
    fn info(&self) -> HistoryInfo {
        self.c.with_running(|r| Ok(r.history())).unwrap()
    }
    fn read(&self) -> (u64, [Option<u64>; 4]) {
        self.c
            .with_running(|r| {
                Ok((
                    r.version(),
                    [
                        r.with_entry(&self.a, &1, |v| v.copied())?,
                        r.with_entry(&self.a, &2, |v| v.copied())?,
                        r.with_entry(&self.b, &1, |v| v.copied())?,
                        r.with_entry(&self.b, &2, |v| v.copied())?,
                    ],
                ))
            })
            .unwrap()
    }
    fn set(&self, v: Option<u64>) -> CommitResult {
        self.c.commit(&mut self.edit(v)).unwrap()
    }
}
fn path(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nos-t26-{}-{label}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir.join("startup")
}
fn open(
    p: &Path,
    records: usize,
    keys: usize,
) -> std::result::Result<Pair, StartupError<ConfigError>> {
    let mut builder = ConfigTables::default();
    builder.history_limits(HistoryLimits { records, keys });
    let a = builder
        .register_persistent::<A, _>(HashMap::new(), model)
        .unwrap();
    let b = builder
        .register_persistent::<B, _>(BTreeMap::new(), model)
        .unwrap();
    let c = builder.startup(p, |init| {
        let ports = init.table(&a)?;
        let bindings = init.table(&b)?;
        init.add_validator(move |v| {
            let check = |k: &u64| {
                if v.with_entry(&bindings, k, |x| x.is_some())?
                    && !v.with_entry(&ports, k, |x| x.is_some())?
                {
                    return Err(ConfigError::Invalid("reference"));
                }
                Ok(())
            };
            v.changed(&ports, check)?;
            v.changed(&bindings, check)
        });
        Ok(())
    })?;
    Ok(Pair {
        a: c.table(&a).unwrap(),
        b: c.table(&b).unwrap(),
        c,
    })
}
#[test]
fn images_and_inverse() {
    let l = open(&path("inverse"), 16, 64).unwrap();
    let c = &l.c;
    let mut stale = l.edit(Some(9));
    assert_eq!(c.commit(&mut c.begin()).unwrap().changed, 0);
    l.set(Some(1));
    assert_eq!(l.set(Some(1)).changed, 0);
    assert!(matches!(
        c.commit(&mut stale),
        Err(ConfigError::Conflict(_))
    ));
    l.set(Some(2));
    l.set(Some(3));
    l.set(None);
    assert_eq!(l.info().records, 4);
    let mut pending = l.edit(Some(8));
    let mut disjoint = c.begin();
    disjoint.edit(&l.a, 3, Some(8)).unwrap();
    assert_eq!(c.rollback(4).unwrap().changed, 0);
    assert_eq!(c.rollback(0).unwrap().changed, 0);
    REJECT.set(true);
    assert_eq!(c.rollback(1), Err(ConfigError::Invalid("model")));
    REJECT.set(false);
    for i in 0..=4 {
        probe::FAIL.set(Some(i));
        assert_eq!(c.rollback(1), Err(ConfigError::Execution));
        probe::FAIL.set(None);
        assert_eq!(l.read(), (4, [None; 4]));
        assert_eq!(l.info().records, 4);
    }
    let mut s = l.a.subscribe(NonZeroUsize::new(2).unwrap()).unwrap();
    s.resync(|_, _| Ok(())).unwrap();
    assert_eq!(
        c.rollback(1),
        Ok(CommitResult {
            version: 5,
            changed: 4
        })
    );
    assert_eq!(l.read(), (5, [Some(1); 4]));
    let info = c.with_running(|v| Ok(v.commit_info(5).unwrap())).unwrap();
    assert_eq!((info.version, info.changed, info.tables), (5, 4, 2));
    let update = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(s.next())
        .unwrap();
    assert!(
        matches!(update,crate::data::SubscriptionUpdate::Changes{keys,version:5} if keys.len()==2)
    );
    assert!(matches!(
        c.commit(&mut pending),
        Err(ConfigError::Conflict(_))
    ));
    c.commit(&mut disjoint).unwrap();
    for (target, x) in [(4, None), (3, Some(3)), (2, Some(2)), (0, None)] {
        c.rollback(target).unwrap();
        assert_eq!(l.read().1, [x; 4]);
    }
}
#[test]
fn limits_and_gap() {
    for (records, keys, n) in [(0, 8, 0), (8, 0, 0), (2, 20, 2), (8, 9, 2), (8, 3, 0)] {
        let l = open(&path("limits"), records, keys).unwrap();
        for i in 1..=5 {
            l.set(Some(i));
        }
        assert_eq!(
            l.info(),
            HistoryInfo {
                current: 5,
                oldest_target: 5 - n,
                records: n as usize,
                keys: 4 * n as usize
            }
        );
        assert_eq!(l.c.rollback(4 - n), Err(ConfigError::HistoryUnavailable));
        assert_eq!(l.c.rollback(6), Err(ConfigError::HistoryUnavailable));
        l.c.rollback(5 - n).unwrap();
    }
    let p = path("gap");
    let l = open(&p, 4, 2).unwrap();
    let one = |v| {
        let mut tx = l.c.begin();
        tx.edit(&l.a, 1, Some(v)).unwrap();
        l.c.commit(&mut tx).unwrap()
    };
    one(1);
    l.set(Some(2));
    one(3);
    assert_eq!(l.info().oldest_target, 2);
    assert_eq!(l.c.rollback(1), Err(ConfigError::HistoryUnavailable));
    l.c.rollback(2).unwrap();
    assert_eq!(l.read(), (4, [Some(2); 4]));
}
#[test]
fn startup_rejection() {
    let p = path("corrupt");
    let l = open(&p, 0, 0).unwrap();
    l.set(Some(1));
    l.c.save(&p).unwrap();
    let bytes = fs::read(&p).unwrap();
    let reject = |buf: &[u8]| {
        fs::write(&p, buf).unwrap();
        assert!(open(&p, 1, 1).is_err());
        assert_eq!(fs::read(&p).unwrap(), buf);
    };
    for i in 0..bytes.len() {
        reject(&bytes[..i]);
    }
    let mut corrupt = bytes.clone();
    corrupt[12] ^= 1;
    reject(&corrupt);
    for payload in [
        "?",
        r#"["X",0]"#,
        r#"["A",0]"#,
        "[\"A\",0]\n[\"A\",0]",
        "[\"A\",2]\n[1,2]\n[1,3]\n[\"B\",0]",
        "[\"A\",1]\n[0,1]\n[\"B\",0]",
        "[\"A\",1]\n[1,0]\n[\"B\",0]",
        "[\"A\",0]\n[\"B\",1]\n[1,1]",
    ] {
        let mut body = bytes[..12].to_vec();
        body.extend(payload.as_bytes());
        body.push(b'\n');
        body.extend(persistence::checksum(&body).to_le_bytes());
        reject(&body);
    }
    let mut body = bytes[..bytes.len() - 4].to_vec();
    body[0] = 77;
    body.extend(persistence::checksum(&body).to_le_bytes());
    reject(&body);
    assert!(matches!(
        open(&p, 1, 1),
        Err(StartupError::UnsupportedFormat(77))
    ));
    fs::remove_dir_all(p.parent().unwrap()).unwrap()
}
#[test]
fn save_failures_and_order() {
    let p = path("save");
    let l = open(&p, 8, 32).unwrap();
    let c = &l.c;
    let stale = p.with_file_name(format!(".nos-startup-{}-0", std::process::id()));
    fs::write(&stale, b"old").unwrap();
    l.set(Some(1));
    c.save(&p).unwrap();
    assert_eq!(fs::read(&stale).unwrap(), b"old");
    let old = fs::read(&p).unwrap();
    l.set(Some(2));
    let mut tx = l.edit(Some(4));
    for fail in [
        Stage::Create,
        Stage::Write,
        Stage::FileSync,
        Stage::Rename,
        Stage::DirectorySync,
    ] {
        let result = c.save_with(&p, |step| {
            if step == fail {
                Err(io::ErrorKind::PermissionDenied.into())
            } else {
                Ok(())
            }
        });
        if fail == Stage::DirectorySync {
            assert!(matches!(result, Err(StartupError::DirectorySync(_))));
            assert_eq!(open(&p, 4, 16).unwrap().read(), l.read());
        } else {
            assert!(matches!(result, Err(StartupError::Io(_))));
            assert_eq!(fs::read(&p).unwrap(), old);
        }
        assert_eq!(l.info().records, 2);
        assert_eq!(fs::read_dir(p.parent().unwrap()).unwrap().count(), 2);
    }
    assert!(c.save(p.parent().unwrap()).is_err());
    assert!(c.save(&p.join("bad")).is_err());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&p, fs::Permissions::from_mode(0o000)).unwrap();
        if !std::process::Command::new("id")
            .arg("-u")
            .output()
            .unwrap()
            .stdout
            .starts_with(b"0\n")
        {
            assert!(
                matches!(open(&p,1,1),Err(StartupError::Io(e)) if e.kind()==io::ErrorKind::PermissionDenied)
            );
        }
        fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let gate = Barrier::new(2);
    thread::scope(|scope| {
        let first = scope.spawn(|| {
            c.save_with(&p, |s| {
                if s == Stage::Rename {
                    gate.wait();
                    gate.wait();
                }
                Ok(())
            })
            .unwrap()
        });
        gate.wait();
        assert!(c.saves.try_lock().is_err());
        c.commit(&mut tx).unwrap();
        c.rollback(1).unwrap();
        let second = scope.spawn(|| c.save(&p).unwrap());
        gate.wait();
        assert_eq!(first.join().unwrap(), 2);
        assert_eq!(second.join().unwrap(), 4);
    });
    let fresh = open(&p, 8, 32).unwrap();
    assert_eq!(fresh.read(), l.read());
    assert_eq!(fresh.info().records, 0);
    assert_eq!(fresh.set(Some(5)).version, 5);
    assert_eq!(fresh.c.rollback(3), Err(ConfigError::HistoryUnavailable));
    fs::remove_dir_all(p.parent().unwrap()).unwrap()
}
#[cfg(target_os = "linux")]
mod endurance26;
#[test]
fn million_incremental() {
    let mut builder = ConfigTables::default();
    builder.history_limits(HistoryLimits {
        records: 4,
        keys: 4,
    });
    let token = builder
        .register::<A, _>(Counted((1..=1_000_000).map(|k| (k, 1)).collect()), model)
        .unwrap();
    let c = builder.freeze().unwrap();
    let t = c.table(&token).unwrap();
    ITER.set(0);
    GET.set(0);
    WRITES.set(0);
    for i in 2..=4 {
        let mut tx = c.begin();
        tx.edit(&t, 10, Some(i)).unwrap();
        c.commit(&mut tx).unwrap();
    }
    assert_eq!(c.rollback(0).unwrap().changed, 1);
    println!(
        "million get={} writes={} iterations={}",
        GET.get(),
        WRITES.get(),
        ITER.get()
    );
    assert_eq!((GET.get(), WRITES.get(), ITER.get()), (7, 4, 0));
}
#[test]
fn linearized_inverse() {
    let l = open(&path("linear"), 8, 32).unwrap();
    l.set(Some(1));
    l.set(Some(2));
    let gate = Arc::new(Barrier::new(2));
    let mut pending = l.edit(Some(3));
    thread::scope(|s| {
        let job = s.spawn(|| {
            probe::PAUSE.set(Some((2, gate.clone())));
            l.c.rollback(1)
        });
        gate.wait();
        assert!(l.c.instance.state.try_read().is_err());
        let other = s.spawn(|| l.c.commit(&mut pending));
        gate.wait();
        assert_eq!(job.join().unwrap().unwrap().version, 3);
        assert!(matches!(
            other.join().unwrap(),
            Err(ConfigError::Conflict(_))
        ));
    });
    assert_eq!(l.read(), (3, [Some(1); 4]));
}
#[test]
fn patricia() {
    #[derive(Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    struct Key(u8);
    impl nos_contract::PrefixKey for Key {
        const MAX_BITS: u16 = 8;
        fn prefix_len(&self) -> u16 {
            8
        }
        fn bit_at(&self, i: u16) -> Option<bool> {
            (i < 8).then(|| self.0 & (128 >> i) != 0)
        }
    }
    struct P;
    impl TableSpec for P {
        type Key = Key;
        type Entry = u64;
        const NAME: &'static str = "trie";
    }
    let file = path("trie");
    let start = || {
        let mut b = ConfigTables::default();
        b.history_limits(HistoryLimits {
            records: 3,
            keys: 10,
        });
        let r = b
            .register_persistent::<P, _>(crate::data::PatriciaTrie::default(), |_, _| Ok(()))
            .unwrap();
        let c = b.startup(&file, |_| Ok(())).unwrap();
        let t = c.table(&r).unwrap();
        (c, t)
    };
    {
        let (c, t) = start();
        for i in 1..=2 {
            let mut tx = c.begin();
            tx.edit(&t, Key(7), Some(i)).unwrap();
            c.commit(&mut tx).unwrap();
        }
        c.rollback(1).unwrap();
        c.save(&file).unwrap();
    }
    let (_c, t) = start();
    assert_eq!(t.with_entry(&Key(7), |x| x.copied()), Ok(Some(1)));
    fs::remove_dir_all(file.parent().unwrap()).unwrap();
}
#[test]
fn panic_during_registration() {
    thread_local! {static LEFT:Cell<usize>=const{Cell::new(0)};}
    #[derive(Eq, PartialEq, Hash)]
    struct Key(u64);
    impl Clone for Key {
        fn clone(&self) -> Self {
            let n = LEFT.get();
            assert_ne!(n, 1, "injected key clone");
            LEFT.set(n.saturating_sub(1));
            Self(self.0)
        }
    }
    struct T;
    impl TableSpec for T {
        type Key = Key;
        type Entry = u64;
        const NAME: &'static str = "clone";
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    for point in [1, 3] {
        let mut b = ConfigTables::default();
        b.history_limits(HistoryLimits {
            records: 2,
            keys: 4,
        });
        let r = b.register::<T, _>(HashMap::new(), |_, _| Ok(())).unwrap();
        let c = b.freeze().unwrap();
        let t = c.table(&r).unwrap();
        let mut s = t.subscribe(NonZeroUsize::MIN).unwrap();
        s.resync(|_, _| Ok(())).unwrap();
        rt.block_on(async {
            let task = tokio::spawn(async move { s.next().await });
            tokio::task::yield_now().await;
            let mut tx = c.begin();
            tx.edit(&t, Key(1), Some(2)).unwrap();
            LEFT.set(point);
            assert_eq!(c.commit(&mut tx), Err(ConfigError::Panicked));
            LEFT.set(0);
            assert_eq!(
                c.with_running(|r| Ok(r.history())),
                Err(ConfigError::Unavailable)
            );
            assert!(matches!(
                tokio::time::timeout(std::time::Duration::from_secs(2), task)
                    .await
                    .unwrap()
                    .unwrap(),
                Err(ConfigError::Unavailable)
            ));
        });
    }
}

#[cfg(target_os = "linux")]
mod performance;
