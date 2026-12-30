use super::*;
use std::{
    collections::BTreeMap,
    sync::{Arc, Barrier},
    thread,
};
struct A;
struct B;
struct C;
macro_rules! spec {
    ($s:ident) => {
        impl TableSpec for $s {
            type Key = u64;
            type Entry = u64;
            const NAME: &'static str = stringify!($s);
        }
    };
}
spec!(A);
spec!(B);
spec!(C);
thread_local! {static REJECT:Cell<bool>=const{Cell::new(false)};}
fn model(k: &u64, v: Option<&u64>) -> std::result::Result<(), &'static str> {
    if *k == 0 || v == Some(&0) || REJECT.get() && v.is_some() {
        Err("model")
    } else {
        Ok(())
    }
}
struct Lab {
    center: ConfigCenter,
    a: ConfigTable<A>,
    b: ConfigTable<B>,
    c: ConfigTable<C>,
}
fn lab(n: u64) -> Lab {
    let mut builder = ConfigTables::default();
    let pairs = (1..=n).map(|k| (k, 1));
    let a = builder
        .register::<A, _>(pairs.clone().collect::<HashMap<_, _>>(), model)
        .unwrap();
    let b = builder
        .register::<B, _>(pairs.clone().collect::<BTreeMap<_, _>>(), model)
        .unwrap();
    let c = builder
        .register::<C, _>(pairs.collect::<HashMap<_, _>>(), model)
        .unwrap();
    let mut center = builder.freeze().unwrap();
    let ports = center.table(&a).unwrap();
    let bindings = center.table(&b).unwrap();
    // Test model: binding k references port k. Both directions use one point query.
    center
        .add_validator(move |view| {
            let validate = |k: &u64| {
                let bound = view.with_entry(&bindings, k, |x| x.is_some())?;
                if bound && !view.with_entry(&ports, k, |x| x.is_some())? {
                    return Err(ConfigError::Invalid("reference"));
                }
                Ok(())
            };
            view.changed(&bindings, validate)?;
            view.changed(&ports, validate)
        })
        .unwrap();
    let t = center.table(&c).unwrap();
    center
        .add_validator(move |v| {
            v.changed(&t, |k| {
                if v.with_entry(&t, k, |x| x == Some(&u64::MAX))? {
                    Err(ConfigError::Invalid("reserved"))
                } else {
                    Ok(())
                }
            })
        })
        .unwrap();
    Lab {
        a: center.table(&a).unwrap(),
        b: center.table(&b).unwrap(),
        c: center.table(&c).unwrap(),
        center,
    }
}
impl Lab {
    fn gen_edit(&self, k: u64, value: Option<u64>) -> Candidate {
        let mut tx = self.center.begin();
        tx.edit(&self.a, k, value).unwrap();
        tx.edit(&self.b, k, value).unwrap();
        tx.edit(&self.c, k, value).unwrap();
        tx
    }
    fn read(&self, k: u64) -> Result<(u64, Option<u64>)> {
        self.center.with_running(|v| {
            let a = v.with_entry(&self.a, &k, |x| x.copied())?;
            assert_eq!(a, v.with_entry(&self.b, &k, |x| x.copied())?);
            assert_eq!(a, v.with_entry(&self.c, &k, |x| x.copied())?);
            Ok((v.version(), a))
        })
    }
    fn one(&self, k: u64, v: Option<u64>) -> Candidate {
        let mut a = self.center.begin();
        a.edit(&self.a, k, v).unwrap();
        a
    }
}
#[test]
fn mutations_conflict_idempotence_aba() {
    let l = lab(0);
    let c = &l.center;
    let mut x = l.one(1, Some(1));
    let mut y = l.one(1, Some(2));
    let mut mixed = l.one(1, Some(1));
    mixed.edit(&l.b, 1, Some(2)).unwrap();
    assert_eq!(
        c.commit(&mut x),
        Ok(CommitResult {
            changed: 1,
            version: 1
        })
    );
    assert!(x.is_empty());
    assert_eq!(c.commit(&mut y), Err(ConfigError::Conflict("A")));
    assert_eq!(y.len(), 1);
    assert_eq!(
        c.commit(&mut mixed),
        Ok(CommitResult {
            changed: 1,
            version: 2
        })
    );
    assert_eq!(l.a.reader.version(), Ok(1));
    assert_eq!(c.commit(&mut mixed).unwrap().changed, 0);
    let mut stale = l.one(1, Some(4));
    let mut delete = l.gen_edit(1, None);
    let mut duplicate = l.one(1, Some(3));
    c.commit(&mut l.one(1, Some(3))).unwrap();
    assert_eq!(
        c.commit(&mut duplicate),
        Ok(CommitResult {
            changed: 0,
            version: 3
        })
    );
    assert_eq!(c.commit(&mut stale), Err(ConfigError::Conflict("A")));
    assert_eq!(c.commit(&mut delete), Err(ConfigError::Conflict("A")));
    c.commit(&mut l.one(1, Some(1))).unwrap();
    assert_eq!(c.commit(&mut stale).unwrap().version, 5);
    let mut d = l.gen_edit(1, None);
    let mut e = l.gen_edit(1, None);
    assert_eq!(c.commit(&mut d).unwrap().changed, 2);
    assert_eq!(
        c.commit(&mut e),
        Ok(CommitResult {
            changed: 0,
            version: 6
        })
    );
    assert_eq!(l.read(1), Ok((6, None)));
    let mut unchanged = l.one(1, Some(8));
    unchanged.edit(&l.a, 1, None).unwrap();
    assert_eq!(c.commit(&mut unchanged).unwrap().version, 6);
    assert_eq!(
        lab(1).center.commit(&mut unchanged),
        Err(ConfigError::ForeignInstance)
    );
    c.instance.state.write().unwrap().version = u64::MAX;
    assert_eq!(
        c.commit(&mut l.one(1, Some(9))),
        Err(ConfigError::VersionExhausted)
    );
    assert_eq!(l.read(1), Ok((u64::MAX, None)));
}
#[test]
fn validation_retry_and_final_view() {
    let l = lab(0);
    let c = &l.center;
    let mut x = c.begin();
    x.edit(&l.b, 1, Some(1)).unwrap();
    assert_eq!(c.commit(&mut x), Err(ConfigError::Invalid("reference")));
    assert_eq!(l.read(1), Ok((0, None)));
    x.edit(&l.a, 1, Some(1)).unwrap();
    x.edit(&l.c, 1, Some(u64::MAX)).unwrap();
    assert_eq!(c.commit(&mut x), Err(ConfigError::Invalid("reserved")));
    x.edit(&l.c, 1, Some(1)).unwrap();
    REJECT.set(true);
    assert_eq!(c.commit(&mut x), Err(ConfigError::Invalid("model")));
    REJECT.set(false);
    assert_eq!(l.read(1), Ok((0, None)));
    assert_eq!(c.commit(&mut x).unwrap().changed, 3);
    assert_eq!(
        c.commit(&mut l.one(1, None)),
        Err(ConfigError::Invalid("reference"))
    );
    assert_eq!(l.read(1), Ok((1, Some(1))));
    assert_eq!(c.commit(&mut l.gen_edit(1, None)).unwrap().version, 2);
    let mut binding = c.begin();
    binding.edit(&l.b, 2, Some(9)).unwrap();
    c.commit(&mut l.one(2, Some(8))).unwrap();
    assert_eq!(c.commit(&mut binding).unwrap().version, 4);
}
#[test]
fn lock_order_and_reentry() {
    let l = lab(1);
    let f = lab(1);
    let c = &l.center;
    let mut tx = l.gen_edit(1, Some(2));
    c.with_running(|view| {
        assert_eq!(c.commit(&mut tx), Err(ConfigError::Reentrant));
        assert_eq!(l.a.with_entry(&1, |_| ()), Err(ConfigError::Reentrant));
        assert_eq!(
            view.with_entry(&f.a, &1, |_| ()),
            Err(ConfigError::ForeignInstance)
        );
        assert_eq!(
            view.with_entry(&l.a, &1, |_| view.with_entry(&l.a, &1, |_| ())),
            Ok(Err(ConfigError::Reentrant))
        );
        assert_eq!(tx.edit(&l.a, 2, Some(2)), Err(ConfigError::Reentrant));
        Ok(())
    })
    .unwrap();
}

#[test]
fn undo_and_retry() {
    for n in [0, 1, 2, 3, 5] {
        let l = lab(1);
        let mut x = l.gen_edit(1, None);
        x.edit(&l.a, 2, Some(9)).unwrap();
        x.edit(&l.a, 3, Some(9)).unwrap();
        probe::FAIL.set(Some(n));
        probe::METRICS.take();
        assert_eq!(l.center.commit(&mut x), Err(ConfigError::Execution));
        let m = probe::METRICS.take();
        assert_eq!((m.writes, m.undone), (n, n));
        assert_eq!(l.read(1), Ok((0, Some(1))));
        assert_eq!(l.read(2), Ok((0, None)));
        assert_eq!(l.read(3), Ok((0, None)));
        probe::FAIL.set(None);
        assert_eq!(
            l.center.commit(&mut x),
            Ok(CommitResult {
                version: 1,
                changed: 5
            })
        );
    }
}
#[test]
fn barrier_atomic_reads() {
    for fail in [None, Some(1), Some(2), Some(3)] {
        let l = lab(1);
        let c = &l.center;
        let mut tx = l.gen_edit(1, Some(2));
        let mut first = c.begin();
        let untouched = c.begin();
        let pause = Arc::new(Barrier::new(2));
        let at = fail.unwrap_or(1);
        let ready = Barrier::new(5);
        thread::scope(|s| {
            let writer = s.spawn(|| {
                probe::PAUSE.set(Some((at, pause.clone())));
                probe::FAIL.set(fail);
                c.commit(&mut tx)
            });
            pause.wait();
            assert!(c.instance.state.try_read().is_err());
            let a = s.spawn(|| {
                ready.wait();
                l.read(1)
            });
            let b = s.spawn(|| {
                ready.wait();
                l.b.with_entry(&1, |x| x.copied())
            });
            let d = s.spawn(|| {
                ready.wait();
                untouched.with_entry(&l.c, &1, |x| x.copied())
            });
            let e = s.spawn(|| {
                ready.wait();
                first.edit(&l.a, 1, Some(3)).unwrap();
                first
            });
            ready.wait();
            assert!(!a.is_finished() && !b.is_finished() && !d.is_finished() && !e.is_finished());
            pause.wait();
            let version = u64::from(fail.is_none());
            let expected = Some(version + 1);
            assert_eq!(
                writer.join().unwrap(),
                if fail.is_some() {
                    Err(ConfigError::Execution)
                } else {
                    Ok(CommitResult {
                        version,
                        changed: 3,
                    })
                }
            );
            assert_eq!(a.join().unwrap(), Ok((version, expected)));
            assert_eq!(b.join().unwrap(), Ok(expected));
            assert_eq!(d.join().unwrap(), Ok(expected));
            let mut first = e.join().unwrap();
            first.edit(&l.a, 1, expected).unwrap();
            assert!(first.is_empty());
        });
    }
}
#[test]
fn parallel_writers() {
    for (key, value) in [(2, 3), (1, 3), (1, 2)] {
        let l = lab(2);
        let mut a = l.gen_edit(1, Some(2));
        let mut b = l.gen_edit(key, Some(value));
        let barrier = Barrier::new(2);
        thread::scope(|s| {
            let first = s.spawn(|| {
                barrier.wait();
                l.center.commit(&mut a)
            });
            barrier.wait();
            let second = l.center.commit(&mut b);
            let results = [first.join().unwrap(), second];
            let conflicts = results
                .iter()
                .filter(|v| matches!(v, Err(ConfigError::Conflict(_))))
                .count();
            assert_eq!(conflicts, usize::from(key == 1 && value == 3));
            let expected = if key == 2 { 2 } else { 1 };
            assert_eq!(l.read(1).unwrap().0, expected);
            assert_eq!(
                results.iter().flatten().map(|v| v.changed).sum::<usize>(),
                expected as usize * 3
            );
            if key == 2 {
                assert_eq!(l.read(2), Ok((2, Some(3))))
            }
        });
    }
}

fn isolated(l: &Lab) {
    assert_eq!(l.a.with_entry(&1, |_| ()), Err(ConfigError::Unavailable));
    assert_eq!(l.read(1), Err(ConfigError::Unavailable));
    let mut tx = l.center.begin();
    assert_eq!(tx.edit(&l.a, 1, None), Err(ConfigError::Unavailable));
    assert_eq!(l.center.commit(&mut tx), Err(ConfigError::Unavailable));
    let f = lab(1);
    f.center.commit(&mut f.gen_edit(1, Some(9))).unwrap();
    assert_eq!(f.read(1), Ok((1, Some(9))));
    let (mut w, r) = crate::data::share_table(crate::data::Table::<A>::new());
    w.upsert(1, 5).unwrap();
    assert_eq!(r.with_entry(&1, |x| x.copied()), Ok(Some(5)));
}
#[test]
fn undo_failure_and_poison() {
    let l = lab(1);
    let mut x = l.gen_edit(1, Some(2));
    probe::FAIL.set(Some(1));
    probe::UNDO.set(true);
    assert_eq!(l.center.commit(&mut x), Err(ConfigError::UndoFailed));
    probe::FAIL.set(None);
    probe::UNDO.set(false);
    assert_eq!(l.center.instance.state.read().unwrap().version, 0);
    assert_eq!(
        l.a.reader.version().unwrap()
            + l.b.reader.version().unwrap()
            + l.c.reader.version().unwrap(),
        1
    );
    isolated(&l);
    let l = lab(1);
    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            let _guard = l.center.instance.state.write().unwrap();
            panic!("transaction poison")
        }))
        .is_err()
    );
    assert!(l.center.instance.state.is_poisoned());
    isolated(&l);
}
thread_local! {
    static READ_PANIC:Cell<bool>=const{Cell::new(false)};
    static PANIC:Cell<bool>=const{Cell::new(false)};
    static GET:Cell<usize>=const{Cell::new(0)};
    static ITER:Cell<usize>=const{Cell::new(0)};
    static WRITES:Cell<usize>=const{Cell::new(0)};
}
struct Counted(HashMap<u64, u64>);
impl Storage for Counted {
    type Key = u64;
    type Entry = u64;
    fn get(&self, k: &u64) -> Option<&u64> {
        assert!(!READ_PANIC.get(), "storage read panic");
        GET.set(GET.get() + 1);
        self.0.get(k)
    }
    fn iter(&self) -> impl Iterator<Item = (&u64, &u64)> {
        ITER.set(ITER.get() + 1);
        self.0.iter()
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn insert(&mut self, k: u64, v: u64) -> Option<u64> {
        WRITES.set(WRITES.get() + 1);
        let old = self.0.insert(k, v);
        assert!(!PANIC.get(), "storage panic after mutation");
        old
    }
    fn remove(&mut self, k: &u64) -> Option<u64> {
        WRITES.set(WRITES.get() + 1);
        self.0.remove(k)
    }
}
fn counted(n: u64) -> Lab {
    let mut b = ConfigTables::default();
    let a = b
        .register::<A, _>(Counted((1..=n).map(|k| (k, 1)).collect()), model)
        .unwrap();
    let r = b.register::<B, _>(BTreeMap::new(), model).unwrap();
    let s = b.register::<C, _>(HashMap::new(), model).unwrap();
    let mut center = b.freeze().unwrap();
    let t = center.table(&a).unwrap();
    center
        .add_validator(move |v| {
            v.changed(&t, |k| {
                v.with_entry(&t, k, |_| ())?;
                v.with_entry(&t, &(k + 1), |_| ())
            })
        })
        .unwrap();
    Lab {
        a: center.table(&a).unwrap(),
        b: center.table(&r).unwrap(),
        c: center.table(&s).unwrap(),
        center,
    }
}
#[test]
fn storage_panic_and_poison() {
    for prior in [false, true] {
        let l = counted(1);
        let mut x = l.one(1, Some(8));
        PANIC.set(true);
        if prior {
            let mut state = l.center.instance.state.write().unwrap();
            let writer = state
                .writers
                .get_mut(&TypeId::of::<A>())
                .unwrap()
                .downcast_mut::<WriteHandle<A, Counted>>()
                .unwrap();
            assert!(catch_unwind(AssertUnwindSafe(|| writer.upsert(1, 7))).is_err());
        }
        assert_eq!(
            l.center.commit(&mut x),
            Err(if prior {
                ConfigError::Poisoned
            } else {
                ConfigError::Panicked
            })
        );
        PANIC.set(false);
        assert_eq!(l.a.reader.version(), Err(crate::data::Poisoned));
        let lock = l
            .center
            .instance
            .state
            .read()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(lock.version, 0);
        drop(lock);
        isolated(&l);
    }
}
#[test]
fn bounded_transaction() {
    for n in [1000, 10000, 100000, 1000000] {
        let l = counted(n);
        assert_eq!(ITER.take(), 1);
        GET.take();
        WRITES.take();
        let mut x = l.one(1, Some(2));
        assert_eq!(GET.take(), 1);
        probe::FAIL.set(Some(1));
        assert_eq!(l.center.commit(&mut x), Err(ConfigError::Execution));
        probe::FAIL.set(None);
        let undo = (GET.take(), WRITES.take(), ITER.take());
        assert_eq!(undo, (2, 2, 0));
        assert_eq!(l.center.commit(&mut x).unwrap().changed, 1);
        let commit = (GET.take(), WRITES.take(), ITER.take());
        assert_eq!(commit, (2, 1, 0));
        println!("N={n} (gets,writes,iter) undo={undo:?} commit={commit:?}");
    }
}
#[path = "../../../../../../tools/t24/perf.rs"]
mod perf;
#[cfg(target_os = "linux")]
#[path = "../../../../../../tools/t24/soak.rs"]
mod soak;

#[test]
fn read_panic_fails_closed() {
    let l = counted(1);
    let cached = l.one(1, Some(7));
    READ_PANIC.set(true);
    assert_eq!(l.a.with_entry(&1, |_| ()), Err(ConfigError::Panicked));
    READ_PANIC.set(false);
    assert_eq!(
        cached.with_entry(&l.a, &1, |_| ()),
        Err(ConfigError::Unavailable)
    );
    isolated(&l);
}

#[test]
fn independent_centers_and_read_scope() {
    let l = lab(1);
    let mut f = lab(1);
    let sync = Barrier::new(2);
    thread::scope(|s| {
        let blocked = s.spawn(|| {
            let mut tx = l.gen_edit(1, Some(2));
            sync.wait();
            l.center.commit(&mut tx)
        });
        l.center
            .with_running(|v| {
                sync.wait();
                assert!(l.center.instance.state.try_write().is_err());
                assert_eq!(v.version(), 0);
                assert_eq!(v.with_entry(&l.a, &1, |e| e.copied())?, Some(1));
                thread::scope(|other| {
                    other
                        .spawn(|| f.center.commit(&mut f.gen_edit(1, Some(7))))
                        .join()
                        .unwrap()
                        .unwrap();
                });
                assert!(!blocked.is_finished());
                assert_eq!(v.with_entry(&l.b, &1, |e| e.copied())?, Some(1));
                Ok(())
            })
            .unwrap();
        blocked.join().unwrap().unwrap();
    });
    assert_eq!(l.read(1), Ok((1, Some(2))));
    assert_eq!(f.read(1), Ok((1, Some(7))));
    assert_eq!(
        f.center.add_validator(|_| Ok(())),
        Err(ConfigError::AlreadyStarted)
    );
}

#[test]
fn exact_idempotent_view_and_preimage() {
    struct Labels;
    #[derive(Clone)]
    struct Label(u64, u64);
    impl PartialEq for Label {
        fn eq(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }
    impl TableSpec for Labels {
        type Key = u64;
        type Entry = Label;
        const NAME: &'static str = "labels";
    }
    let mut b = ConfigTables::default();
    let token = b
        .register::<Labels, _>(HashMap::new(), |_, _| Ok(()))
        .unwrap();
    let mut c = b.freeze().unwrap();
    let labels = c.table(&token).unwrap();
    let check = c.table(&token).unwrap();
    c.add_validator(move |v| {
        if v.with_entry(&check, &2, |v| v.is_some())? {
            assert_eq!(v.with_entry(&check, &1, |v| v.unwrap().1)?, 99);
        }
        Ok(())
    })
    .unwrap();
    let mut mixed = c.begin();
    mixed.edit(&labels, 1, Some(Label(1, 12))).unwrap();
    mixed.edit(&labels, 2, Some(Label(2, 34))).unwrap();
    let mut first = c.begin();
    first.edit(&labels, 1, Some(Label(1, 99))).unwrap();
    c.commit(&mut first).unwrap();
    assert_eq!(c.commit(&mut mixed).unwrap().changed, 1);
    let mut undo = c.begin();
    undo.edit(&labels, 2, Some(Label(3, 78))).unwrap();
    probe::FAIL.set(Some(1));
    assert_eq!(c.commit(&mut undo), Err(ConfigError::Execution));
    probe::FAIL.set(None);
    assert_eq!(labels.with_entry(&2, |v| v.unwrap().1), Ok(34));
}
#[cfg(target_os = "linux")]
#[path = "../../../../../../tools/t25/endurance.rs"]
mod endurance;
#[cfg(target_os = "linux")]
#[path = "../../../../../../tools/t25/notify.rs"]
mod notify;
mod t26;
#[cfg(target_os = "linux")]
#[path = "../../../../../../tools/t25/timing.rs"]
mod timing;
