use SubscriptionUpdate::*;
use nos_contract::PrefixKey;
use nos_platform::data::*;
use std::{
    collections::{BTreeMap, HashSet},
    future::Future,
    num::NonZeroUsize as Size,
    ops::Bound::*,
    task::{Context, Poll, Waker},
};

struct Rows<const OTHER: bool = false>;
impl<const O: bool> TableSpec for Rows<O> {
    type Key = u32;
    type Entry = u32;
    const NAME: &'static str = if O { "other" } else { "rows" };
}
fn size(n: usize) -> Size {
    Size::new(n).unwrap()
}
fn run(f: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(f)
}

#[test]
fn borrowed_storage_returns_old_values() {
    #[derive(Debug, PartialEq)]
    struct Item(u32);
    let mut b = BTreeMap::new();
    assert!(Storage::is_empty(&b));
    assert_eq!(Storage::insert(&mut b, 1, Item(2)), None);
    assert!(Storage::contains(&b, &1));
    assert_eq!(Storage::insert(&mut b, 1, Item(3)), Some(Item(2)));
    assert_eq!(Storage::len(&b), 1);
    let v = Storage::iter(&b).next().unwrap().1;
    assert!(std::ptr::eq(v, Storage::get(&b, &1).unwrap()));
    assert_eq!(Storage::remove(&mut b, &1), Some(Item(3)));
    assert_eq!(Storage::remove(&mut b, &1), None);
    assert!(Storage::is_empty(&b));
}

#[test]
fn native_trait_and_public_ranges_match_predicate() {
    let mut t = Tables::new();
    let req = t.require_ordered::<Rows>();
    let mut map = BTreeMap::new();
    for full in [false, true] {
        if full {
            map.extend([(1, 10), (3, 30), (5, 50)]);
        }
        let mut other = Tables::new();
        let q = other.require_ordered::<Rows>();
        let _w = other.create_ordered::<Rows, _>(map.clone()).unwrap();
        let r = other.prepare().unwrap().reader(&q).unwrap();
        let mut limits = vec![Unbounded];
        for k in &[0, 1, 2, 3, 4, 5, 6] {
            limits.extend([Included(k), Excluded(k)]);
        }
        for &lo in &limits {
            for &hi in &limits {
                let bounds = (lo, hi);
                let expected: Vec<_> = map
                    .keys()
                    .copied()
                    .filter(|k| std::ops::RangeBounds::<u32>::contains(&bounds, k))
                    .collect();
                assert_eq!(
                    OrderedStorage::range(&map, bounds)
                        .map(|(&k, _)| k)
                        .collect::<Vec<_>>(),
                    expected
                );
                let mut actual = vec![];
                let count = r.range(bounds, size(8), |&k, _| actual.push(k)).unwrap();
                assert_eq!((count, actual), (expected.len(), expected));
            }
        }
    }
    let mut w = t.create_ordered::<Rows, _>(map).unwrap();
    let r = t.prepare().unwrap().reader(&req).unwrap();
    w.remove(&3).unwrap();
    for k in 0..=6 {
        r.seek(&k, |v| {
            assert_eq!(v.map(|(&k, _)| k), [1, 5].into_iter().find(|x| *x >= k))
        })
        .unwrap();
        r.next(&k, |v| {
            assert_eq!(v.map(|(&k, _)| k), [1, 5].into_iter().find(|x| *x > k))
        })
        .unwrap();
    }
}

#[test]
fn pages_are_live_and_bounded() {
    let mut t = Tables::new();
    let req = t.require_ordered::<Rows>();
    let mut w = t.create_ordered::<Rows, _>(BTreeMap::new()).unwrap();
    let r = t.prepare().unwrap().reader(&req).unwrap();
    let page = |last: Option<u32>, n, expected: &[(u32, u32)]| {
        let mut items = vec![];
        let p = r
            .page(
                (Included(&2), Excluded(&10)),
                last.as_ref(),
                size(n),
                |&k, &v| items.push((k, v)),
            )
            .unwrap();
        assert_eq!(items, expected);
        assert_eq!(
            (p.count, p.last_key),
            (items.len(), items.last().map(|x| x.0))
        );
        p.last_key
    };
    page(None, 2, &[]);
    for k in [0, 2, 4, 6, 8, 9, 10] {
        w.insert(k, k).unwrap();
    }
    let first = page(None, 2, &[(2, 2), (4, 4)]);
    w.remove(&4).unwrap();
    w.remove(&8).unwrap();
    w.update(6, 60).unwrap();
    w.insert(3, 3).unwrap();
    w.insert(5, 5).unwrap();
    let second = page(first, 1, &[(5, 5)]);
    let end = page(second, 2, &[(6, 60), (9, 9)]);
    page(end, 2, &[]);
    page(Some(1), 256, &[(2, 2), (3, 3), (5, 5), (6, 60), (9, 9)]);
    page(Some(u32::MAX), 64, &[]);
}

#[test]
fn million_tail_uses_index() {
    use std::{cell::Cell, cmp::Ordering};
    thread_local! {static COMPARISONS:Cell<usize>=const{Cell::new(0)};}
    #[derive(Clone, PartialEq, Eq, Hash)]
    struct Key(u32);
    impl Ord for Key {
        fn cmp(&self, rhs: &Self) -> Ordering {
            COMPARISONS.set(COMPARISONS.get() + 1);
            self.0.cmp(&rhs.0)
        }
    }
    impl PartialOrd for Key {
        fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
            Some(self.cmp(rhs))
        }
    }
    struct Large;
    struct Item(u32);
    impl TableSpec for Large {
        type Key = Key;
        type Entry = Item;
        const NAME: &'static str = "large";
    }
    let mut t = Tables::new();
    let req = t.require_ordered::<Large>();
    let b: BTreeMap<_, _> = (0..1_000_000).map(|k| (Key(k), Item(k))).collect();
    let _w = t.create_ordered::<Large, _>(b).unwrap();
    let r = t.prepare().unwrap().reader(&req).unwrap();
    for start in [1, 500_000, 999_936] {
        COMPARISONS.set(0);
        let mut next = start;
        let p = r
            .page(
                (Unbounded, Unbounded),
                Some(&Key(start - 1)),
                size(64),
                |k, v| {
                    assert_eq!((k.0, v.0), (next, next));
                    next += 1;
                },
            )
            .unwrap();
        assert_eq!((p.count, p.last_key.unwrap().0), (64, start + 63));
        let comparisons = COMPARISONS.get();
        println!("start={start} comparisons={comparisons}");
        assert!(comparisons < 256);
    }
}

#[test]
fn unsupported_capabilities_fail_before_start() {
    #[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Hash)]
    struct Net(u32);
    impl PrefixKey for Net {
        const MAX_BITS: u16 = 32;
        fn prefix_len(&self) -> u16 {
            32
        }
        fn bit_at(&self, index: u16) -> Option<bool> {
            (index < 32).then(|| self.0 & (1 << (31 - index)) != 0)
        }
    }
    struct Prefixes;
    impl TableSpec for Prefixes {
        type Key = Net;
        type Entry = u32;
        const NAME: &'static str = "nets";
    }
    let mut t = Tables::new();
    t.require_ordered::<Rows>();
    t.require_prefix::<Prefixes>();
    let _h = t.create::<Rows>().unwrap();
    let _b = t.create_ordered::<Prefixes, _>(BTreeMap::new()).unwrap();
    assert!(matches!(
        t.create::<Prefixes>(),
        Err(DirectoryError::Duplicate("nets"))
    ));
    assert_eq!(
        t.prepare().err().unwrap(),
        vec![
            DirectoryError::Unsupported("rows", Capability::Ordered),
            DirectoryError::Unsupported("nets", Capability::Prefix)
        ]
    );
}

#[test]
fn generic_and_public_readers_share_existing_contract() {
    let (mut w, r) = share_table(Table::<Rows, BTreeMap<_, _>>::new());
    w.insert(3, 4).unwrap();
    assert_eq!(r.with_entry(&3, |v| v.copied()), Ok(Some(4)));
    assert_eq!(r.version(), Ok(1));
    run(async {
        let mut t = Tables::new();
        let q = t.require::<Rows>();
        let o = t.require_ordered::<Rows>();
        let mut w = t.create_ordered::<Rows, _>(BTreeMap::new()).unwrap();
        let p = t.prepare().unwrap();
        let r = p.reader(&q).unwrap();
        let ordered = p.reader(&o).unwrap();
        let mut a = r.subscribe(size(1)).unwrap();
        let mut b = ordered.subscribe(size(4)).unwrap();
        for s in [&mut a, &mut b] {
            assert!(matches!(s.next().await.unwrap(), ResyncRequired));
            assert_eq!(s.resync(|_, _| panic!()), Ok(0));
        }
        assert!(matches!(
            std::pin::pin!(a.next()).poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        w.upsert(1, 2).unwrap();
        assert_eq!(r.get_cloned(&1), Ok(Some(2)));
        assert!(
            matches!(a.next().await.unwrap(),Changes{version:1,keys} if keys==HashSet::from([1]))
        );
        w.remove(&1).unwrap();
        w.upsert(2, 3).unwrap();
        assert_eq!(r.version(), Ok(3));
        assert_eq!(r.version(), ordered.version());
        assert!(matches!(a.next().await.unwrap(), ResyncRequired));
        assert!(
            matches!(b.next().await.unwrap(),Changes{version:3,keys} if keys==HashSet::from([1,2]))
        );
        assert_eq!(a.resync(|k, v| assert_eq!((*k, *v), (2, 3))), Ok(3));
        drop(a);
        w.remove(&2).unwrap();
        drop(w);
        assert!(
            matches!(b.next().await.unwrap(),Changes{version:4,keys} if keys==HashSet::from([2]))
        );
        assert!(matches!(b.next().await.unwrap(), Closed));
    });
}

#[test]
fn coexistence_and_same_spec_cross_instance_isolation() {
    run(async {
        let mut t = Tables::new();
        let mut u = Tables::new();
        let mut h = t.create::<Rows>().unwrap();
        let mut b = t.create_ordered::<Rows<true>, _>(BTreeMap::new()).unwrap();
        let mut independent = u.create_ordered::<Rows, _>(BTreeMap::new()).unwrap();
        let (q, o, z) = (
            t.require::<Rows>(),
            t.require::<Rows<true>>(),
            u.require::<Rows>(),
        );
        let (p, j) = (t.prepare().unwrap(), u.prepare().unwrap());
        assert!(matches!(j.reader(&q), Err(DirectoryError::WrongInstance)));
        let (r, s, x) = (
            p.reader(&q).unwrap(),
            p.reader(&o).unwrap(),
            j.reader(&z).unwrap(),
        );
        let mut sub = x.subscribe(size(1)).unwrap();
        sub.resync(|_, _| panic!()).unwrap();
        h.insert(1, 11).unwrap();
        b.insert(1, 22).unwrap();
        assert_eq!(x.version(), Ok(0));
        assert!(matches!(
            std::pin::pin!(sub.next()).poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
        independent.insert(2, 33).unwrap();
        assert!(
            matches!(sub.next().await.unwrap(),Changes{version:1,keys} if keys==HashSet::from([2]))
        );
        assert_eq!(r.get_cloned(&1), Ok(Some(11)));
        assert_eq!(s.get_cloned(&1), Ok(Some(22)));
        assert_eq!(x.get_cloned(&1), Ok(None));
    });
}

#[test]
fn differential_batches_versions_sets_and_snapshots() {
    run(async {
        let mut a = Tables::new();
        let mut b = Tables::new();
        let mut h = a.create::<Rows>().unwrap();
        let mut t = b.create_ordered::<Rows, _>(BTreeMap::new()).unwrap();
        let (x, y) = (a.require::<Rows>(), b.require::<Rows>());
        let (r, s) = (
            a.prepare().unwrap().reader(&x).unwrap(),
            b.prepare().unwrap().reader(&y).unwrap(),
        );
        let (mut left, mut right) = (r.subscribe(size(4)).unwrap(), s.subscribe(size(4)).unwrap());
        let snapshot = |sub: &mut PublicSubscription<Rows>| {
            let mut map = BTreeMap::new();
            let ver = sub
                .resync(|&k, &v| {
                    map.insert(k, v);
                })
                .unwrap();
            (map, ver)
        };
        assert_eq!(snapshot(&mut left), snapshot(&mut right));
        let mut overflows = 0;
        for i in 0..2000u32 {
            let k = i % 31;
            let ops = || {
                use Mutation::*;
                let mut v = vec![
                    Upsert(k, i),
                    Update(k, i + 1),
                    Insert(k, i),
                    Remove((k + 1) % 31),
                ];
                if i % 10 == 0 {
                    v.extend((0..5).map(|j| Upsert(32 + j, i)));
                }
                v
            };
            assert_eq!(h.apply_batch(ops()).unwrap(), t.apply_batch(ops()).unwrap());
            assert_eq!(r.version(), s.version());
            match (left.next().await.unwrap(), right.next().await.unwrap()) {
                (ResyncRequired, ResyncRequired) => {
                    assert_eq!(i % 10, 0);
                    overflows += 1;
                }
                (
                    Changes {
                        keys: a,
                        version: v,
                    },
                    Changes {
                        keys: b,
                        version: u,
                    },
                ) => {
                    assert_eq!(v, u);
                    assert_eq!(r.version(), Ok(v));
                    assert_eq!(a, b);
                    assert!(a.contains(&k) && a.len() <= 2);
                }
                _ => panic!("divergence"),
            }
            assert_eq!(snapshot(&mut left), snapshot(&mut right));
        }
        assert_eq!(overflows, 200);
        println!(
            "rounds=2000 version={} rows={} overflows={overflows}",
            s.version().unwrap(),
            s.len().unwrap()
        );
    });
}
