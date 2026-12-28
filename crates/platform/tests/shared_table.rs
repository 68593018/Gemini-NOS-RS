use nos_platform::data::{
    Poisoned, ReadHandle, SharedWriteError, Table, TableSpec, WriteError, WriteHandle, share_table,
};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{
    Arc, Barrier,
    atomic::{AtomicUsize, Ordering},
};
use std::thread;

struct Labels;
impl TableSpec for Labels {
    type Key = u32;
    type Entry = Label;
    const NAME: &'static str = "labels";
}

#[derive(Debug, PartialEq, Eq)]
struct Label(String);

#[test]
fn existing_non_clone_entries_are_borrowed_from_one_table() {
    let mut table = Table::<Labels>::new();
    let label = Label("port".into());
    let buffer = label.0.as_ptr();
    table.insert(1, label).unwrap();
    table.insert(2, Label("second".into())).unwrap();
    let (mut writer, reader) = share_table(table);
    let other = reader.clone();
    let inspect = |r: &ReadHandle<Labels>| {
        r.with_entry(&1, |entry| {
            let label = entry.unwrap();
            assert_eq!(label.0.as_ptr(), buffer);
            std::ptr::from_ref(label)
        })
        .unwrap()
    };
    assert_eq!(inspect(&reader), inspect(&other));
    assert_eq!(other.len(), Ok(2));
    assert_eq!(reader.with_entry(&2, |v| v.unwrap().0.len()), Ok(6));
    writer.update(1, Label("updated".into())).unwrap();
    for r in [reader, other] {
        assert_eq!(r.with_entry(&1, |v| v.unwrap().0.len()), Ok(7));
        assert_eq!(r.with_entry(&3, |v| v.is_none()), Ok(true));
    }
}

struct Numbers;
impl TableSpec for Numbers {
    type Key = u32;
    type Entry = u32;
    const NAME: &'static str = "numbers";
}

#[test]
fn writes_keep_table_semantics() {
    let (mut w, r) = share_table(Table::<Numbers>::new());
    assert_eq!(r.is_empty(), Ok(true));
    w.insert(1, 10).unwrap();
    assert_eq!(
        w.insert(1, 11),
        Err(SharedWriteError::Rejected(WriteError::AlreadyExists(11)))
    );
    assert_eq!(
        w.update(2, 12),
        Err(SharedWriteError::Rejected(WriteError::Missing(12)))
    );
    assert_eq!(r.contains(&2), Ok(false));
    assert_eq!(r.with_entry(&1, |v| v.copied()), Ok(Some(10)));
    assert_eq!(w.upsert(1, 20), Ok(Some(10)));
    assert_eq!(w.upsert(2, 30), Ok(None));
    assert_eq!(w.remove(&1), Ok(Some(20)));
    assert_eq!(w.remove(&1), Ok(None));
    assert_eq!(r.len(), Ok(1));
}

#[test]
fn simultaneous_readers_and_independent_tables() {
    let (mut a, reader) = share_table(Table::<Numbers>::new());
    let (mut b, other) = share_table(Table::<Numbers>::new());
    a.insert(1, 42).unwrap();
    let inside = Barrier::new(4);
    thread::scope(|scope| {
        for _ in 0..3 {
            let r = reader.clone();
            let inside = &inside;
            scope.spawn(move || {
                let result = r.with_entry(&1, |v| {
                    inside.wait();
                    inside.wait();
                    v.copied()
                });
                assert_eq!(result, Ok(Some(42)));
            });
        }
        inside.wait();
        let result = b.insert(1, 99);
        inside.wait();
        result.unwrap();
    });
    assert_eq!(other.with_entry(&1, |v| v.copied()), Ok(Some(99)));
    assert_eq!(reader.with_entry(&1, |v| v.copied()), Ok(Some(42)));
}

#[test]
fn racing_reads_and_writer_transfer() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<WriteHandle<Numbers>>();
    send_sync::<ReadHandle<Numbers>>();
    let (mut writer, reader) = share_table(Table::<Numbers>::new());
    writer.insert(0, 0).unwrap();
    let phase = Barrier::new(4);
    thread::scope(|scope| {
        let phase = &phase;
        scope.spawn(move || {
            for n in 1..=128 {
                phase.wait();
                writer.update(0, n).unwrap();
                phase.wait();
            }
        });
        for _ in 0..3 {
            let r = reader.clone();
            scope.spawn(move || {
                let read = || r.with_entry(&0, |v| *v.unwrap()).unwrap();
                let mut valid = true;
                for n in 1..=128 {
                    phase.wait();
                    let value = read();
                    valid &= value == n - 1 || value == n;
                    phase.wait();
                    valid &= read() == n;
                }
                assert!(valid);
            });
        }
    });
    assert_eq!(reader.with_entry(&0, |v| v.copied()), Ok(Some(128)));
}

#[test]
fn last_handle_releases_each_table_independently() {
    #[derive(Debug)]
    struct Counted(Arc<AtomicUsize>);
    impl Drop for Counted {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    struct Counts;
    impl TableSpec for Counts {
        type Key = u32;
        type Entry = Counted;
        const NAME: &'static str = "counts";
    }
    let drops = Arc::new(AtomicUsize::new(0));
    let create = || {
        let (mut w, r) = share_table(Table::<Counts>::new());
        w.insert(1, Counted(Arc::clone(&drops))).unwrap();
        (w, r)
    };
    let (a, r) = create();
    let (b, s) = create();
    let last = r.clone();
    drop(r);
    drop(a);
    drop(s);
    assert_eq!(last.contains(&1), Ok(true));
    assert_eq!(drops.load(Ordering::SeqCst), 0);
    drop(b);
    assert_eq!(drops.load(Ordering::SeqCst), 1);
    drop(last);
    assert_eq!(drops.load(Ordering::SeqCst), 2);
}

#[test]
fn write_panic_poisons_only_its_table() {
    #[derive(Debug)]
    struct Bomb(bool);
    impl Drop for Bomb {
        fn drop(&mut self) {
            assert!(!self.0, "old entry panicked during update");
        }
    }
    struct Bombs;
    impl TableSpec for Bombs {
        type Key = u32;
        type Entry = Bomb;
        const NAME: &'static str = "bombs";
    }
    let (mut w, r) = share_table(Table::<Bombs>::new());
    let (_, other) = share_table(Table::<Bombs>::new());
    w.insert(1, Bomb(true)).unwrap();
    let panic = catch_unwind(AssertUnwindSafe(|| w.update(1, Bomb(false))));
    assert!(panic.is_err());
    assert_eq!(
        r.with_entry(&1, |_| panic!("must not run")),
        Err::<(), _>(Poisoned)
    );
    assert_eq!(r.clone().contains(&1), Err(Poisoned));
    assert_eq!(r.len(), Err(Poisoned));
    assert_eq!(r.is_empty(), Err(Poisoned));
    assert!(matches!(
        w.insert(2, Bomb(false)),
        Err(SharedWriteError::Poisoned)
    ));
    assert!(matches!(
        w.update(1, Bomb(false)),
        Err(SharedWriteError::Poisoned)
    ));
    assert!(matches!(w.upsert(1, Bomb(false)), Err(Poisoned)));
    assert!(matches!(w.remove(&1), Err(Poisoned)));
    assert_eq!(other.is_empty(), Ok(true));
}

#[test]
fn read_panic_releases_without_poisoning() {
    let (mut w, r) = share_table(Table::<Numbers>::new());
    assert!(catch_unwind(|| r.with_entry(&1, |_| panic!("reader failed"))).is_err());
    w.insert(1, 42).unwrap();
    assert_eq!(r.contains(&1), Ok(true));
}

#[test]
fn three_readers_check_every_one_of_100000_entries() {
    let (mut w, r) = share_table(Table::<Numbers>::new());
    for i in 0..100_000 {
        w.insert(i, i + 1).unwrap();
    }
    drop(w);
    thread::scope(|scope| {
        for _ in 0..3 {
            let reader = r.clone();
            scope.spawn(move || {
                assert_eq!(reader.len(), Ok(100_000));
                for i in 0..100_000 {
                    assert_eq!(reader.with_entry(&i, |v| v.copied()), Ok(Some(i + 1)));
                }
            });
        }
    });
}
