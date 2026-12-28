use nos_platform::data::{Mutation::*, *};
use std::cell::Cell;
use std::hash::{Hash, Hasher};
use std::num::NonZeroUsize;
use std::task::{Context, Poll, Waker};

thread_local! {
    static CLONES:Cell<usize>=const{Cell::new(0)};
    static HASHES:Cell<usize>=const{Cell::new(0)};
}

// Payload distinguishes equal keys. The first representative must survive.
#[derive(Debug)]
struct Key(u32, u32);
impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}
impl Eq for Key {}
impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        HASHES.set(HASHES.get() + 1);
        self.0.hash(state);
    }
}
impl Clone for Key {
    fn clone(&self) -> Self {
        CLONES.set(CLONES.get() + 1);
        Self(self.0, self.1)
    }
}
struct Rows;
impl TableSpec for Rows {
    type Key = Key;
    type Entry = u32;
    const NAME: &'static str = "rows";
}

fn subscribe(r: &ReadHandle<Rows>, limit: usize) -> Subscription<Rows> {
    let mut s = r.subscribe(NonZeroUsize::new(limit).unwrap()).unwrap();
    s.resync(|_, _| {}).unwrap();
    s
}

fn next(s: &mut Subscription<Rows>) -> SubscriptionUpdate<Key> {
    let Poll::Ready(Ok(update)) =
        std::pin::pin!(s.next()).poll(&mut Context::from_waker(Waker::noop()))
    else {
        panic!("expected ready")
    };
    update
}

fn check(s: &mut Subscription<Rows>, version: u64, expected: &[(u32, u32)]) {
    let SubscriptionUpdate::Changes { keys, version: v } = next(s) else {
        panic!()
    };
    let mut got: Vec<_> = keys.into_iter().map(|k| (k.0, k.1)).collect();
    got.sort_unstable();
    assert_eq!(v, version);
    assert_eq!(got, expected);
}

#[test]
fn owned_key_one_hash_and_no_duplicate_replacement() {
    let (mut w, r) = share_table(Table::<Rows>::new());
    let mut s = subscribe(&r, 3);
    w.upsert(Key(1, 10), 1).unwrap();
    HASHES.take();
    CLONES.take();
    w.upsert(Key(2, 20), 2).unwrap();
    // No growth here: one lookup in the table and one insertion in the slot.
    assert_eq!(HASHES.take(), 2);
    assert_eq!(CLONES.take(), 1);
    w.upsert(Key(1, 11), 3).unwrap();
    assert_eq!(CLONES.take(), 1);
    check(&mut s, 3, &[(1, 10), (2, 20)]);
}

#[test]
fn full_slot_duplicate_new_key_and_recovery() {
    let (mut w, r) = share_table(Table::<Rows>::new());
    let mut small = subscribe(&r, 3);
    let mut full = subscribe(&r, 3);
    let mut large = subscribe(&r, 5);
    w.apply_batch((0..3).map(|k| Insert(Key(k, k), k)).collect())
        .unwrap();
    w.apply_batch(vec![Update(Key(1, 8), 8), Remove(Key(2, 9))])
        .unwrap();
    check(&mut small, 5, &[(0, 0), (1, 1), (2, 2)]);
    w.apply_batch(vec![Upsert(Key(3, 3), 3), Remove(Key(0, 7))])
        .unwrap();
    assert!(matches!(
        next(&mut full),
        SubscriptionUpdate::ResyncRequired
    ));
    check(&mut small, 7, &[(0, 7), (3, 3)]);
    check(&mut large, 7, &[(0, 0), (1, 1), (2, 2), (3, 3)]);
    let mut values = Vec::new();
    assert_eq!(full.resync(|k, v| values.push((k.0, *v))), Ok(7));
    values.sort_unstable();
    assert_eq!(values, [(1, 8), (3, 3)]);
    w.remove(&Key(1, 99)).unwrap();
    check(&mut full, 8, &[(1, 99)]);
}

#[test]
fn newer_window_does_not_prove_absence_in_an_older_window() {
    let (mut w, r) = share_table(Table::<Rows>::new());
    let mut first = subscribe(&r, 8);
    let mut older = subscribe(&r, 8);
    let mut third = subscribe(&r, 8);
    let mut last = subscribe(&r, 8);
    w.upsert(Key(7, 0), 0).unwrap();
    check(&mut first, 1, &[(7, 0)]);
    third.resync(|_, _| {}).unwrap();
    CLONES.take();
    w.apply_batch(vec![Upsert(Key(7, 1), 1), Upsert(Key(8, 2), 2)])
        .unwrap();
    // Two saved keys, then 2 + 1 + 2 fresh keys. Last consumes saved keys.
    assert_eq!(CLONES.take(), 7);
    check(&mut first, 3, &[(7, 1), (8, 2)]);
    check(&mut older, 3, &[(7, 0), (8, 2)]);
    check(&mut third, 3, &[(7, 1), (8, 2)]);
    check(&mut last, 3, &[(7, 0), (8, 2)]);
}

#[test]
fn repeated_cycles_keep_first_key_and_last_delete_and_detect_a_new_tail() {
    for tail in [false, true] {
        let (mut w, r) = share_table(Table::<Rows>::new());
        let mut full = subscribe(&r, 16);
        let mut other = subscribe(&r, 17);
        let mut ops: Vec<_> = (0..63).map(|i| Upsert(Key(i % 16, i), i)).collect();
        ops.push(Remove(Key(15, 63)));
        if tail {
            ops.push(Upsert(Key(16, 64), 64));
        }
        HASHES.take();
        assert_eq!(w.apply_batch(ops).unwrap().len(), 64 + usize::from(tail));
        let hashes = HASHES.take();
        let mut expected: Vec<_> = (0..16).map(|i| (i, i)).collect();
        if tail {
            assert!(matches!(
                next(&mut full),
                SubscriptionUpdate::ResyncRequired
            ));
            expected.push((16, 64));
        } else {
            // Uncompacted registration would require at least 64 + 2 * 64 hashes.
            assert!(hashes < 192);
            check(&mut full, 64, &expected);
        }
        check(&mut other, 64 + u64::from(tail), &expected);
        assert_eq!(r.len().unwrap(), 15 + usize::from(tail));
        r.with_all(|k, _| assert_ne!(k.0, 15)).unwrap();
    }
}

#[test]
fn detached_view_and_following_changes_cover_deletions() {
    let (mut w, r) = share_table(Table::<Rows>::new());
    let mut s = subscribe(&r, 2);
    w.upsert(Key(1, 0), 10).unwrap();
    w.upsert(Key(2, 0), 20).unwrap();
    let mut view = Vec::new();
    let v = s.resync(|k, value| view.push((k.clone(), *value))).unwrap();
    // While this consumer owns its snapshot, the writer and another
    // subscriber can both proceed to the next version.
    let mut fast = subscribe(&r, 2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            w.apply_batch(vec![Remove(Key(1, 1)), Update(Key(2, 1), 21)])
                .unwrap();
            check(&mut fast, 4, &[(1, 1), (2, 1)]);
        });
    });
    view.sort_by_key(|(k, _)| k.0);
    assert_eq!(v, 2);
    assert_eq!(view, [(Key(1, 0), 10), (Key(2, 0), 20)]);
    check(&mut s, 4, &[(1, 1), (2, 1)]);
    let mut fresh = Vec::new();
    assert_eq!(s.resync(|k, value| fresh.push((k.clone(), *value))), Ok(4));
    assert_eq!(fresh, [(Key(2, 0), 21)]);
}
