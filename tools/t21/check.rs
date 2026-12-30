use super::*;
use nos_contract::TableSpec;
mod key;
use key::*;
use std::collections::{BTreeMap, HashMap};

type Trie<const W: u16> = PatriciaTrie<Net<W>, u64>;
fn covers<const W: u16>(a: Net<W>, b: Net<W>) -> bool {
    a.1 <= b.1 && Net::new(b.0, a.1) == a
}
fn inspect<const W: u16>(t: &Trie<W>) -> [usize; 4] {
    fn visit<const W: u16>(n: &Node<Net<W>, u64>, s: &mut [usize; 4]) {
        s[0] += 1;
        if n.value.is_some() {
            assert_eq!(n.depth, n.key.1);
            s[1] += 1
        } else {
            assert!(n.child.iter().all(Option::is_some))
        }
        if n.child.iter().all(Option::is_some) {
            s[2] += 1
        }
        for (i, c) in n.child.iter().enumerate() {
            if let Some(c) = c {
                assert!(c.depth > n.depth && c.depth <= c.key.1);
                assert_eq!(Net::<W>::new(c.key.0, n.depth), Net::new(n.key.0, n.depth));
                assert_eq!(side(&c.key, n.depth), i);
                s[3] += (c.depth - n.depth - 1) as usize;
                visit(c, s);
            }
        }
    }
    let mut stats = [0; 4];
    if let Some(n) = &t.root {
        visit(n, &mut stats)
    }
    assert_eq!(stats[1], t.len());
    assert!(stats[0] <= t.len() * 2);
    stats
}
fn topology<const W: u16>() {
    let mut t = Trie::<W>::default();
    for len in 0..=W {
        t.insert(Net::new(0, len), len.into());
        inspect(&t);
    }
    let host = Net::host(0);
    assert_eq!(t.ancestors(&host).count(), W as usize);
    for len in (0..=W).rev() {
        assert_eq!(t.remove(&Net::new(0, len)), Some(len.into()));
        inspect(&t);
    }
    assert!(t.root.is_none());
    for i in (0..1024).rev() {
        t.insert(Net::host(i), i as u64);
    }
    assert_eq!(inspect(&t)[0], 2047);
    for i in 0..1024 {
        t.remove(&Net::host(i));
        inspect(&t);
    }
    for _ in 0..64 {
        for i in 0..64 {
            t.insert(Net::host(i), 0);
        }
        t.insert(Net::new(0, W - 6), 1);
        t.insert(Net::host(128), 1);
        t.remove(&Net::host(128));
        assert_eq!(inspect(&t)[0], 127);
    }
    let mut bad = Trie::<W>::default();
    for k in [Net(0, W + 1), Net(1 << 127, 0)] {
        assert!(
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| bad.insert(k, 1))).is_err()
        );
        assert!(bad.is_empty());
    }
    assert_eq!(Net::<W>::new(u128::MAX, 0), Net(0, 0));
    assert_eq!(Net::<W>::new(0, 0).last(), Net::new(u128::MAX, W));
    assert_ne!(Nets::<32>::NAME, Nets::<128>::NAME);
}
#[test]
fn all_lengths_and_compression() {
    topology::<32>();
    topology::<128>()
}

fn differential<const W: u16>() {
    let mut seed = 0xf19a523cbd234785u64 ^ W as u64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let pool: Vec<Net<W>> = (0..512)
        .map(|i| {
            let bits = (random() as u128) << 64 | random() as u128;
            Net::new(
                if i % 3 == 0 { bits >> 12 } else { bits },
                (random() % (W as u64 + 1)) as u16,
            )
        })
        .collect();
    let mut t = Trie::<W>::default();
    let mut h = HashMap::new();
    let mut b = BTreeMap::new();
    let trace: Vec<_> = (0..100000).map(|_| random() as u8).collect();
    if let Ok(dir) = std::env::var("T21_TRACE") {
        std::fs::write(format!("{dir}/width{W}.ops"), &trace).unwrap();
    }
    let pairs = |x: (&Net<W>, &u64)| (*x.0, *x.1);
    for (i, code) in trace.into_iter().enumerate() {
        let k = pool[(i * 113 + code as usize) % 512];
        let q = pool[(i * 7 + code as usize * 3) % 512];
        let limit = i % 17 + 1;
        match code % 12 {
            0..=2 => {
                let v = i as u64;
                assert_eq!(t.insert(k, v), h.insert(k, v));
                b.insert(k, v);
            }
            3 | 4 => {
                assert_eq!(t.remove(&k), h.remove(&k));
                b.remove(&k);
            }
            5 => assert_eq!(t.get(&k), h.get(&k)),
            6 => {
                let mut up: Vec<_> = h.iter().map(pairs).filter(|(a, _)| covers(*a, k)).collect();
                up.sort_by_key(|(a, _)| std::cmp::Reverse(a.1));
                assert_eq!(t.longest_match(&k).map(pairs), up.first().copied());
                up.retain(|(a, _)| *a != k);
                assert_eq!(t.parent(&k).map(pairs), up.first().copied());
                assert_eq!(t.ancestors(&k).map(pairs).collect::<Vec<_>>(), up);
            }
            7 => {
                let down = b.iter().filter(|&(&a, _)| k != a && covers(k, a));
                assert!(t.descendants(&k).eq(down.clone()));
                assert!(
                    t.range((Excluded(&k), Included(&k.last())))
                        .take(limit)
                        .eq(down.take(limit))
                );
            }
            8 => assert_eq!(t.seek(&k), b.range(k..).next()),
            9 => assert_eq!(t.next(&k), b.range((Excluded(k), Unbounded)).next()),
            10 => {
                let l = [Included(&k), Excluded(&k), Unbounded][i % 3];
                let u = [Included(&q), Excluded(&q), Unbounded][i / 3 % 3];
                let expected = b
                    .iter()
                    .filter(|(a, _)| std::ops::RangeBounds::contains(&(l, u), *a));
                assert!(t.range((l, u)).eq(expected), "step {i}");
            }
            _ => assert!(
                t.range((Excluded(&k), Unbounded))
                    .take(limit)
                    .eq(b.range((Excluded(k), Unbounded)).take(limit))
            ),
        }
        assert_eq!(t.len(), h.len(), "step {i}");
        if i % 251 == 0 {
            inspect(&t);
            assert!(t.iter().eq(&b));
        }
    }
    assert!(t.iter().eq(&b));
    println!("W={W} steps=100000 stats={:?}", inspect(&t));
}
#[test]
fn differential_v4() {
    differential::<32>()
}
#[test]
fn differential_v6() {
    differential::<128>()
}

fn scale<const W: u16>() {
    let mut t = Trie::<W>::default();
    for i in 0..1_000_000 {
        t.insert(Net::host(i), i as u64);
    }
    let root = Net::new(0, W - 20);
    for d in 1..=4 {
        t.insert(Net::new(0, d), 0);
    }
    let k = Net::host(999900);
    let miss = Net::new(1 << 127, W);
    for op in [
        "exact",
        "lpm",
        "miss",
        "parent",
        "ancestors",
        "desc",
        "head",
        "mid",
        "tail",
        "default",
    ] {
        VISITS.set(0);
        match op {
            "exact" => assert!(t.contains(&k)),
            "lpm" => assert_eq!(t.longest_match(&k).unwrap().0, &k),
            "miss" => assert!(t.longest_match(&miss).is_none()),
            "parent" => assert_eq!(t.parent(&k).unwrap().0.1, 4),
            "ancestors" => assert_eq!(t.ancestors(&k).count(), 4),
            "desc" => assert_eq!(t.descendants(&root).take(64).count(), 64),
            "default" => {
                t.insert(Net::new(0, 0), 0);
                VISITS.set(0);
                assert_eq!(t.longest_match(&miss).unwrap().0.1, 0);
            }
            _ => {
                let cursor = match op {
                    "head" => 0,
                    "mid" => 500000,
                    _ => 999900,
                };
                assert_eq!(
                    t.range((Excluded(&Net::host(cursor)), Included(&root.last())))
                        .take(64)
                        .count(),
                    64
                );
            }
        }
        let n = VISITS.take();
        println!("W={W} {op} visits={n}");
        assert!(n <= 2 * W as usize + 132);
    }
    println!(
        "W={W} node_bytes={} full={:?}",
        std::mem::size_of::<Node<Net<W>, u64>>(),
        inspect(&t)
    );
    for i in 0..900000 {
        t.remove(&Net::host(i));
    }
    println!("W={W} retained={:?}", inspect(&t));
}
#[test]
#[ignore = "release measurement"]
fn million_visits() {
    scale::<32>();
    scale::<128>()
}

#[test]
fn wrap_and_cancel() {
    use crate::data::*;
    use std::{
        num::NonZeroUsize as Size,
        task::{Context, Poll, Waker},
    };
    let (mut w, r) = share_table(Table::<Nets<32>, Trie<32>>::new());
    crate::data::shared::near_wrap(&r);
    let mut s = r.subscribe(Size::new(8).unwrap()).unwrap();
    assert_eq!(s.resync(|_, _| panic!()), Ok(u64::MAX - 1));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(std::pin::pin!(s.next()).poll(&mut cx).is_pending());
    w.apply_batch(vec![
        Mutation::Upsert(Net::host(0), 0),
        Mutation::Upsert(Net::host(1), 1),
        Mutation::Remove(Net::host(1)),
    ])
    .unwrap();
    assert!(matches!(
        std::pin::pin!(s.next()).poll(&mut cx),
        Poll::Ready(Ok(SubscriptionUpdate::ResyncRequired))
    ));
    assert_eq!(
        s.resync(|k, v| assert_eq!((*k, *v), (Net::host(0), 0))),
        Ok(1)
    );
}

#[test]
fn views_and_live_subtree() {
    use crate::data::*;
    use std::num::NonZeroUsize as Size;
    struct Rows;
    #[derive(Debug)]
    struct Value(u64);
    impl TableSpec for Rows {
        type Key = Net<32>;
        type Entry = Value;
        const NAME: &'static str = "rows";
    }
    let mut t = Tables::new();
    let a = t.require::<Rows>();
    let b = t.require_ordered::<Rows>();
    let c = t.require_prefix::<Rows>();
    let mut w = t
        .create_ordered_prefix::<Rows, _>(PatriciaTrie::default())
        .unwrap();
    assert!(matches!(
        t.create::<Rows>(),
        Err(DirectoryError::Duplicate(_))
    ));
    let p = t.prepare().unwrap();
    let other = Tables::new().prepare().unwrap();
    assert!(matches!(
        other.reader(&a),
        Err(DirectoryError::WrongInstance)
    ));
    let (basic, ordered, prefix) = (
        p.reader(&a).unwrap(),
        p.reader(&b).unwrap(),
        p.reader(&c).unwrap(),
    );
    drop(p);
    let root = Net::new(0, 28);
    for i in [1, 3, 5, 15, 16] {
        w.insert(Net::host(i), Value(i as u64)).unwrap();
    }
    let page = |last: Option<&Net<32>>| {
        let mut values = Vec::new();
        let p = ordered
            .page(
                (Excluded(&root), Included(&root.last())),
                last,
                Size::new(2).unwrap(),
                |_, v| values.push(v.0),
            )
            .unwrap();
        assert_eq!(p.count, values.len());
        (p.last_key, values)
    };
    let (cursor, v) = page(None);
    assert_eq!(v, [1, 3]);
    w.remove(&cursor.unwrap()).unwrap();
    w.insert(Net::host(2), Value(2)).unwrap();
    w.insert(Net::host(4), Value(4)).unwrap();
    w.insert(root, Value(28)).unwrap();
    let (next, v) = page(cursor.as_ref());
    assert_eq!(v, [4, 5]);
    assert_eq!(page(next.as_ref()), (Some(root.last()), vec![15]));
    assert_eq!(page(Some(&root.last())), (None, vec![]));
    assert_eq!(basic.with_entry(&root, |x| x.unwrap().0), Ok(28));
    prefix
        .longest_match(&Net::host(3), |v| assert_eq!(v.unwrap().1.0, 28))
        .unwrap();
    prefix.parent(&root, |v| assert!(v.is_none())).unwrap();
    assert_eq!(
        [basic.version(), ordered.version(), prefix.version()],
        [Ok(9), Ok(9), Ok(9)]
    );
}

#[test]
fn logical_changes_only_and_independent_instances() {
    use crate::data::*;
    use std::{
        num::NonZeroUsize as Size,
        task::{Context, Poll, Waker},
    };
    type S = Nets<128>;
    let make = || {
        let mut t = Tables::new();
        let r = t.require::<S>();
        let w = t
            .create_ordered_prefix::<S, _>(Trie::<128>::default())
            .unwrap();
        (w, t.prepare().unwrap().reader(&r).unwrap())
    };
    let (mut w, r) = make();
    let (mut other, isolated) = make();
    let mut a = r.subscribe(Size::new(4).unwrap()).unwrap();
    let mut b = r.subscribe(Size::MIN).unwrap();
    let mut cx = Context::from_waker(Waker::noop());
    assert!(matches!(
        std::pin::pin!(a.next()).poll(&mut cx),
        Poll::Ready(Ok(SubscriptionUpdate::ResyncRequired))
    ));
    for s in [&mut a, &mut b] {
        assert_eq!(s.resync(|_, _| panic!()), Ok(0));
    }
    let parent = Net::new(0, 57);
    let left = Net::host(1);
    let right = Net::host(3);
    other.upsert(left, 99).unwrap();
    w.apply_batch(vec![
        Mutation::Insert(left, 1),
        Mutation::Insert(right, 2),
        Mutation::Insert(parent, 3),
        Mutation::Update(left, 4),
        Mutation::Remove(right),
        Mutation::Remove(parent),
        Mutation::Remove(parent),
    ])
    .unwrap();
    if let Poll::Ready(Ok(SubscriptionUpdate::Changes { keys, version })) =
        std::pin::pin!(a.next()).poll(&mut cx)
    {
        assert_eq!(version, 6);
        assert_eq!(keys.len(), 3);
        for k in [left, right, parent] {
            assert!(keys.contains(&k));
        }
    } else {
        panic!("expected three logical changes")
    }
    assert!(matches!(
        std::pin::pin!(b.next()).poll(&mut cx),
        Poll::Ready(Ok(SubscriptionUpdate::ResyncRequired))
    ));
    assert_eq!(b.resync(|k, v| assert_eq!((*k, *v), (left, 4))), Ok(6));
    assert_eq!(isolated.get_cloned(&left), Ok(Some(99)));
    assert_eq!(isolated.version(), Ok(1));
    drop(w);
    for s in [&mut a, &mut b] {
        assert!(matches!(
            std::pin::pin!(s.next()).poll(&mut cx),
            Poll::Ready(Ok(SubscriptionUpdate::Closed))
        ));
    }
}

#[test]
fn route_examples_and_equal_bounds() {
    let mut t = Trie::<32>::default();
    let k = |bits: u32, len| Net::new((bits as u128) << 96, len);
    for len in [32, 16, 8, 24] {
        t.insert(k(0x0a010203, len), len as u64);
    }
    for (bits, len) in [
        (0x0a010203, 32),
        (0x0a010204, 24),
        (0x0a010304, 16),
        (0x0a020304, 8),
    ] {
        assert_eq!(t.longest_match(&k(bits, 32)).unwrap().0.1, len);
    }
    let q = k(0x0a010203, 24);
    assert_eq!(t.longest_match(&k(0x0a010203, 21)).unwrap().0.1, 16);
    assert_eq!(t.parent(&k(0x0a010203, 21)).unwrap().0.1, 16);
    assert_eq!(t.descendants(&k(0x0a010203, 21)).count(), 2);
    assert_eq!(t.range((Included(&q), Included(&q))).count(), 1);
    assert_eq!(t.range((Excluded(&q), Excluded(&q))).count(), 0);
    assert_eq!(t.range((Included(&q), Included(&k(0, 0)))).count(), 0);
    assert_eq!(t.range((Excluded(&q), Included(&q))).count(), 0);
    assert_eq!(t.range((Included(&q), Excluded(&q))).count(), 0);
    assert!(t.remove(&q).is_some());
    assert_eq!(t.parent(&k(0x0a010203, 32)).unwrap().0.1, 16);
}
