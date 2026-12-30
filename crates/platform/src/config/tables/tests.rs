use super::*;

use std::collections::BTreeMap;

struct Ports;
struct Routes;
struct Collision;
macro_rules! model {
    ($s:ty,$name:literal) => {
        impl TableSpec for $s {
            type Key = u64;
            type Entry = u64;
            const NAME: &'static str = $name;
        }
    };
}
model!(Ports, "ports");
model!(Routes, "routes");
model!(Collision, "ports");
fn check(k: &u64, v: Option<&u64>) -> Result<(), &'static str> {
    if *k == 0 {
        Err("key")
    } else if v == Some(&0) {
        Err("value")
    } else {
        Ok(())
    }
}
fn setup(n: u64) -> (ConfigCenter, ConfigTable<Ports>, ConfigTable<Routes>) {
    let mut b = ConfigTables::default();
    let p = b
        .register::<Ports, _>((1..=n).map(|x| (x, x)).collect::<HashMap<_, _>>(), check)
        .unwrap();
    let r = b
        .register::<Routes, _>(BTreeMap::from([(1, 99)]), check)
        .unwrap();
    let c = b.freeze().unwrap();
    let p = c.table(&p).unwrap();
    let r = c.table(&r).unwrap();
    (c, p, r)
}
fn read<S: TableSpec<Key = u64, Entry = u64> + 'static>(
    a: &Candidate,
    t: &ConfigTable<S>,
    k: u64,
) -> Option<u64> {
    a.with_entry(t, &k, |v| v.copied()).unwrap()
}
#[test]
fn registration_and_validation() {
    let mut b = ConfigTables::default();
    assert!(matches!(
        b.register::<Ports, _>(HashMap::from([(1, 0)]), check),
        Err(ConfigError::Invalid("value"))
    ));
    let p = b.register::<Ports, _>(HashMap::new(), check).unwrap();
    assert!(matches!(
        b.register::<Ports, _>(HashMap::new(), check),
        Err(ConfigError::Directory(DirectoryError::Duplicate("ports")))
    ));
    assert!(matches!(
        b.register::<Collision, _>(HashMap::new(), check),
        Err(ConfigError::Directory(DirectoryError::WrongSpec("ports")))
    ));
    let (c, t, _) = setup(2);
    assert!(matches!(c.table(&p), Err(DirectoryError::WrongInstance)));
    let mut a = b.freeze().unwrap().begin();
    assert_eq!(a.edit(&t, 1, None), Err(ConfigError::ForeignInstance));
    assert_eq!(
        a.with_entry(&t, &1, |_| ()),
        Err(ConfigError::ForeignInstance)
    );
    let mut a = c.begin();
    assert_eq!(a.edit(&t, 0, None), Err(ConfigError::Invalid("key")));
    assert_eq!(a.edit(&t, 1, Some(0)), Err(ConfigError::Invalid("value")));
    assert_eq!(t.with_entry(&0, |_| ()), Err(ConfigError::Invalid("key")));
    assert!(a.is_empty());
}

#[test]
fn merge_overlay_cancel() {
    let (c, t, r) = setup(1);
    let b = c.begin();
    for key in [1, 2] {
        let original = read(&b, &t, key);
        for first in [None, Some(1), Some(2)] {
            for last in [None, Some(1), Some(2), Some(3)] {
                let mut a = c.begin();
                for value in [first, last] {
                    a.edit(&t, key, value).unwrap();
                    assert_eq!(read(&a, &t, key), value);
                    assert_eq!(a.len(), usize::from(original != value));
                    assert_eq!(read(&b, &t, key), original);
                    assert_eq!(t.reader.version(), Ok(0));
                }
                a.edit(&r, 1, None).unwrap();
                assert_eq!(read(&a, &r, 1), None);
                assert_eq!(read(&b, &r, 1), Some(99));
                assert_eq!(read(&a, &t, key), last);
                a.cancel();
            }
        }
    }
    assert_eq!(r.reader.version(), Ok(0));
    assert_eq!(t.reader.version(), Ok(0));
    assert_eq!(read(&b, &t, 1), Some(1));
    assert_eq!(read(&b, &t, 2), None);
    assert_eq!(Arc::strong_count(&c.instance), 4);
}

#[test]
fn live_fallback_and_recapture() {
    let (c, t, _) = setup(2);
    let mut a = c.begin();
    a.edit(&t, 1, Some(3)).unwrap();
    let mut other = c.begin();
    other.edit(&t, 1, Some(4)).unwrap();
    other.edit(&t, 2, Some(5)).unwrap();
    c.commit(&mut other).unwrap();
    assert_eq!(read(&a, &t, 1), Some(3));
    assert_eq!(read(&a, &t, 2), Some(5));
    a.edit(&t, 1, None).unwrap();
    a.edit(&t, 1, Some(1)).unwrap();
    assert!(a.is_empty());
    assert_eq!(read(&a, &t, 1), Some(4));
    a.edit(&t, 1, None).unwrap();
    a.edit(&t, 1, Some(4)).unwrap();
    assert!(a.is_empty());
}

#[test]
fn bounded_work() {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static GET: AtomicUsize = AtomicUsize::new(0);
    static ITER: AtomicUsize = AtomicUsize::new(0);
    static COPY: AtomicUsize = AtomicUsize::new(0);
    #[derive(PartialEq)]
    struct Value(u64);
    impl Clone for Value {
        fn clone(&self) -> Self {
            COPY.fetch_add(1, Relaxed);
            Self(self.0)
        }
    }
    struct Counted(HashMap<u64, Value>);
    impl Storage for Counted {
        type Key = u64;
        type Entry = Value;
        fn get(&self, k: &u64) -> Option<&Value> {
            GET.fetch_add(1, Relaxed);
            self.0.get(k)
        }
        fn iter(&self) -> impl Iterator<Item = (&u64, &Value)> {
            ITER.fetch_add(1, Relaxed);
            self.0.iter()
        }
        fn len(&self) -> usize {
            self.0.len()
        }
        fn insert(&mut self, k: u64, v: Value) -> Option<Value> {
            self.0.insert(k, v)
        }
        fn remove(&mut self, k: &u64) -> Option<Value> {
            self.0.remove(k)
        }
    }
    struct Spec;
    impl TableSpec for Spec {
        type Key = u64;
        type Entry = Value;
        const NAME: &'static str = "count";
    }
    for n in [1000, 10_000, 100_000, 1_000_000] {
        let mut b = ConfigTables::default();
        let reg = b
            .register::<Spec, _>(Counted((1..=n).map(|x| (x, Value(x))).collect()), |_, _| {
                Ok(())
            })
            .unwrap();
        let c = b.freeze().unwrap();
        let t = c.table(&reg).unwrap();
        assert_eq!(ITER.swap(0, Relaxed), 1);
        let counts = || (GET.load(Relaxed), ITER.load(Relaxed), COPY.load(Relaxed));
        let mut a = c.begin();
        assert_eq!(counts(), (0, 0, 0));
        for v in 2..10002 {
            a.edit(&t, 1, Some(Value(v))).unwrap();
        }
        assert_eq!(a.len(), 1);
        assert_eq!(a.with_entry(&t, &1, |v| v.unwrap().0), Ok(10001));
        assert_eq!(counts(), (1, 0, 1));
        assert_eq!(a.with_entry(&t, &2, |v| v.unwrap().0), Ok(2));
        a.cancel();
        assert_eq!(counts(), (2, 0, 1));
        println!("n={n} get,iter,clone={:?}", counts());
        GET.store(0, Relaxed);
        COPY.store(0, Relaxed);
    }
}

#[test]
fn owned_values_released_on_revert_cancel_and_drop() {
    struct Labels;
    impl TableSpec for Labels {
        type Key = String;
        type Entry = Arc<String>;
        const NAME: &'static str = "labels";
    }
    let key = "eth0".to_owned();
    let old = Arc::new("old".to_owned());
    let new = Arc::new("new".to_owned());
    let mut b = ConfigTables::default();
    let token = b
        .register::<Labels, _>(BTreeMap::from([(key.clone(), old.clone())]), |_, _| Ok(()))
        .unwrap();
    let c = b.freeze().unwrap();
    let t = c.table(&token).unwrap();
    for action in 0..3 {
        let mut a = c.begin();
        a.edit(&t, key.clone(), Some(new.clone())).unwrap();
        assert_eq!(Arc::strong_count(&old), 3);
        assert_eq!(Arc::strong_count(&new), 2);
        match action {
            0 => a.cancel(),
            1 => drop(a),
            _ => {
                a.edit(&t, key.clone(), Some(old.clone())).unwrap();
                assert!(a.changes.is_empty());
            }
        }
        assert_eq!(Arc::strong_count(&old), 2);
        assert_eq!(Arc::strong_count(&new), 1);
    }
}

#[cfg(target_os = "linux")]
#[path = "../../../../../tools/t23/soak.rs"]
mod soak;

#[test]
fn empty_candidate_never_reserves_a_delta() {
    let (c, _, _) = setup(1_000);
    let tx = c.begin();
    assert_eq!(tx.changes.capacity(), 0);
    assert_eq!(tx.len(), 0);
    println!(
        "candidate_inline={} delta_capacity=0",
        size_of::<Candidate>()
    );
}
