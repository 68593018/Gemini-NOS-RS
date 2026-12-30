use nos_contract::PrefixKey;
use nos_model_forwarding::{Confirmed, FibTable};
use nos_model_route::{Entry, NextHop, Prefix, RibTable, Source};
use nos_platform::data::{
    Mutation, OrderedReader, PatriciaTrie, PrefixReader, Reader, SubscriptionUpdate::*, Table,
    TableSpec, Tables, share_table,
};
use std::{
    collections::{BTreeSet, HashSet},
    num::NonZeroUsize,
    ops::Bound::*,
};

fn p(n: u32, l: u8) -> Prefix {
    Prefix::new(n.into(), l).unwrap()
}
fn path(k: Prefix, i: u32) -> Entry {
    Entry {
        destination: k,
        source: Source::Static,
        next_hop: NextHop {
            interface: "lan".into(),
            gateway: Some([10, 0, 0, 1].into()),
            index: i,
        },
    }
}
fn fib(k: Prefix, i: u32) -> Confirmed {
    Confirmed {
        path: path(k, i),
        protocol: 242,
        table: 254,
        metric: 4242,
    }
}
fn size(n: usize) -> NonZeroUsize {
    n.try_into().unwrap()
}

#[test]
fn prefix_contract() {
    let mut keys = Vec::new();
    for ip in [0, 1, 0x0a0000ff, 0x80000000, u32::MAX] {
        for len in 0..=32 {
            let k = p(ip, len);
            let mask = u32::MAX.checked_shl(32 - len as u32).unwrap_or(0);
            assert!(k.is_canonical());
            assert_eq!(k.prefix_len(), u16::from(len));
            assert_eq!(u32::from(k.network()), ip & mask);
            for bit in 0..32 {
                assert_eq!(k.bit_at(bit), Some(ip & mask & (1u32 << (31 - bit)) != 0));
            }
            for bit in [32, 33, 255, u16::MAX] {
                assert_eq!(k.bit_at(bit), None);
            }
            assert_eq!(p(ip & mask, len), k);
            keys.push(k);
        }
    }
    assert_eq!(Prefix::MAX_BITS, 32);
    for length in 33..=255 {
        assert!(Prefix::new([0; 4].into(), length).is_err());
    }
    let sorted: BTreeSet<_> = keys.iter().copied().collect();
    let hashed: HashSet<_> = keys.iter().copied().collect();
    assert_eq!(hashed.len(), sorted.len());
    keys.sort_by_key(|k| (u32::from(k.network()), k.length()));
    keys.dedup();
    assert_eq!(keys, sorted.into_iter().collect::<Vec<_>>());
    assert!(keys.iter().all(|k| hashed.contains(k)));
}

fn check<S: TableSpec<Key = Prefix>>(
    r: &Reader<S>,
    o: &OrderedReader<S>,
    t: &PrefixReader<S>,
    keys: &[Prefix],
) {
    let host = keys[4];
    assert_eq!(r.len().unwrap(), keys.len());
    assert!(r.with_entry(&host, |v| v.is_some()).unwrap());
    assert!(!r.with_entry(&p(1, 32), |v| v.is_some()).unwrap());
    for (key, want) in [
        (host, host),
        (p(1, 32), keys[0]),
        (p(0x0a000002, 32), keys[3]),
        (keys[1], keys[1]),
    ] {
        t.longest_match(&key, |v| assert_eq!(*v.unwrap().0, want))
            .unwrap();
    }
    t.parent(&host, |v| assert_eq!(*v.unwrap().0, keys[3]))
        .unwrap();
    t.parent(&keys[0], |v| assert!(v.is_none())).unwrap();
    let mut a = Vec::new();
    t.ancestors(&host, |k, _| a.push(*k)).unwrap();
    assert_eq!(a, keys[..4].iter().rev().copied().collect::<Vec<_>>());
    a.clear();
    t.descendants(&keys[1], |k, _| a.push(*k)).unwrap();
    assert_eq!(a, keys[2..5]);
    a.clear();
    r.with_all(|k, _| a.push(*k)).unwrap();
    assert_eq!(a, keys);
    o.seek(&keys[1], |v| assert_eq!(*v.unwrap().0, keys[1]))
        .unwrap();
    o.next(&keys[1], |v| assert_eq!(*v.unwrap().0, keys[2]))
        .unwrap();
    o.next(keys.last().unwrap(), |v| assert!(v.is_none()))
        .unwrap();
    a.clear();
    o.range((Excluded(&keys[1]), Included(&host)), size(12), |k, _| {
        a.push(*k)
    })
    .unwrap();
    assert_eq!(a, keys[2..=4]);
    assert_eq!(
        o.range(
            (Included(&host), Excluded(&keys[1])),
            size(1),
            |_, _| panic!()
        )
        .unwrap(),
        0
    );
}

#[tokio::test]
async fn independent_business_tables() {
    let (mut rw, r) = nos_route::create_rib();
    let (mut fw, f) = nos_forwarding::create_fib();
    let keys = [
        p(0, 0),
        p(0x0a000000, 8),
        p(0x0a000000, 16),
        p(0x0a000000, 24),
        p(0x0a000000, 32),
        p(u32::MAX, 32),
    ];
    let mut fast = r.ordered().subscribe(size(32)).unwrap();
    let mut slow = r.ordered().subscribe(size(1)).unwrap();
    for s in [&mut fast, &mut slow] {
        assert!(matches!(s.next().await.unwrap(), ResyncRequired));
        assert_eq!(s.resync(|_, _| panic!()).unwrap(), 0);
    }
    for &k in keys.iter().rev() {
        rw.insert(k, path(k, 1)).unwrap();
    }
    assert!(f.ordered().is_empty().unwrap());
    fw.apply_batch(
        keys.iter()
            .map(|&k| Mutation::Insert(k, fib(k, 2)))
            .collect(),
    )
    .unwrap();
    check(r.ordered(), r.ordered(), r.prefixes(), &keys);
    check(f.ordered(), f.ordered(), f.prefixes(), &keys);
    let mut visited = vec![];
    let page = r
        .ordered()
        .page((Unbounded, Unbounded), None, size(3), |k, _| {
            visited.push(*k)
        })
        .unwrap();
    assert_eq!((page.count, page.last_key), (3, Some(keys[2])));
    rw.remove(&keys[2]).unwrap();
    r.ordered()
        .page(
            (Unbounded, Unbounded),
            page.last_key.as_ref(),
            size(3),
            |k, _| visited.push(*k),
        )
        .unwrap();
    assert_eq!(visited, keys);
    r.prefixes()
        .longest_match(&keys[2], |v| assert_eq!(*v.unwrap().0, keys[1]))
        .unwrap();
    rw.remove(&keys[0]).unwrap();
    r.prefixes()
        .longest_match(&p(1, 32), |v| assert!(v.is_none()))
        .unwrap();
    rw.update(keys[1], path(keys[1], 7)).unwrap();
    assert!(
        matches!(fast.next().await.unwrap(),Changes{version:9,keys:changed} if changed==keys.into_iter().collect())
    );
    assert!(matches!(slow.next().await.unwrap(), ResyncRequired));
    let mut recovered = vec![];
    assert_eq!(slow.resync(|k, _| recovered.push(*k)).unwrap(), 9);
    assert_eq!(recovered, [keys[1], keys[3], keys[4], keys[5]]);
    assert_eq!(f.ordered().version().unwrap(), 6);
    assert_eq!(
        f.ordered().get_cloned(&keys[2]).unwrap(),
        Some(fib(keys[2], 2))
    );
    drop(rw);
    assert!(matches!(fast.next().await.unwrap(), Closed));
    assert!(matches!(slow.next().await.unwrap(), Closed));
    fw.remove(&keys[0]).unwrap();
    assert_eq!(f.ordered().version().unwrap(), 7);
}

#[test]
fn public_and_static_handles() {
    let mut tables = Tables::new();
    let mut w = tables
        .create_ordered_prefix::<RibTable, _>(PatriciaTrie::default())
        .unwrap();
    let b = tables.require::<RibTable>();
    let o = tables.require_ordered::<RibTable>();
    let t = tables.require_prefix::<RibTable>();
    let d = tables.prepare().unwrap();
    let keys = [
        p(0, 0),
        p(0x0a000000, 8),
        p(0x0a000000, 16),
        p(0x0a000000, 24),
        p(0x0a000000, 32),
        p(u32::MAX, 32),
    ];
    for k in keys {
        w.insert(k, path(k, 3)).unwrap();
    }
    check(
        &d.reader(&b).unwrap(),
        &d.reader(&o).unwrap(),
        &d.reader(&t).unwrap(),
        &keys,
    );
    let (mut w, r) = share_table(Table::<FibTable, _>::with_storage(PatriciaTrie::default()));
    let mut s = r.subscribe(size(1)).unwrap();
    s.resync(|_, _| panic!()).unwrap();
    for k in keys {
        w.insert(k, fib(k, 2)).unwrap();
    }
    let mut seen = vec![];
    assert_eq!(s.resync(|k, _| seen.push(*k)).unwrap(), 6);
    assert_eq!(seen, keys);
}

async fn compare<S>(
    mut writer: nos_platform::data::WriteHandle<S, PatriciaTrie<Prefix, S::Entry>>,
    reader: &OrderedReader<S>,
    make: fn(Prefix, u32) -> S::Entry,
) where
    S: TableSpec<Key = Prefix>,
    S::Entry: Clone + std::fmt::Debug + Eq,
{
    let (mut hash, reference) = share_table(Table::<S>::new());
    let mut before = reference.subscribe(size(256)).unwrap();
    let mut after = reader.subscribe(size(256)).unwrap();
    before.resync(|_, _| panic!()).unwrap();
    after.resync(|_, _| panic!()).unwrap();
    for iteration in 0..128 {
        let operations = || {
            let mut ops = vec![];
            for j in 0..64 {
                let key = p(0x0a000000 + ((iteration * 17 + j) * 7919 % 1000), 32);
                ops.push(Mutation::Upsert(key, make(key, iteration)));
                if j % 2 == 0 {
                    ops.push(Mutation::Update(key, make(key, iteration + 1)));
                }
                if j % 5 == 0 {
                    ops.push(Mutation::Remove(key));
                }
                if j % 7 == 0 {
                    ops.push(Mutation::Insert(key, make(key, iteration + 2)));
                }
            }
            ops
        };
        assert_eq!(
            hash.apply_batch(operations()).unwrap(),
            writer.apply_batch(operations()).unwrap()
        );
        let (
            Changes {
                keys: a,
                version: x,
            },
            Changes {
                keys: b,
                version: y,
            },
        ) = (before.next().await.unwrap(), after.next().await.unwrap())
        else {
            panic!("missed changes")
        };
        assert_eq!((a, x), (b, y));
        assert_eq!(reference.version().unwrap(), reader.version().unwrap());
        let mut left = vec![];
        let mut right = vec![];
        reference
            .with_all(|p, v| left.push((*p, v.clone())))
            .unwrap();
        reader
            .range((Unbounded, Unbounded), NonZeroUsize::MAX, |p, v| {
                right.push((*p, v.clone()))
            })
            .unwrap();
        left.sort_by_key(|e| e.0);
        assert_eq!(left, right);
    }
    println!(
        "{} versions={} batches=128",
        S::NAME,
        reader.version().unwrap()
    );
}

#[tokio::test]
async fn hash_differential() {
    let (writer, r) = nos_route::create_rib();
    compare(writer, r.ordered(), path).await;
    let (writer, f) = nos_forwarding::create_fib();
    compare(writer, f.ordered(), fib).await;
}

#[test]
fn batches_are_atomic_and_subtree_pages_are_bounded() {
    let (mut w, r) = nos_route::create_rib();
    let root = p(0x0a000000, 24);
    let end = root.last_host();
    assert_eq!(end, p(0x0a0000ff, 32));
    assert_eq!(p(0, 0).last_host(), p(u32::MAX, 32));
    assert_eq!(p(2, 31).last_host(), p(3, 32));
    assert_eq!(end.last_host(), end);
    let ops = |v| {
        (0..257)
            .map(|i| {
                let k = p(0x0a000000 + i, 32);
                Mutation::Upsert(k, path(k, v))
            })
            .collect()
    };
    w.apply_batch(ops(0)).unwrap();
    let gate = std::sync::Barrier::new(2);
    std::thread::scope(|s| {
        s.spawn(|| {
            gate.wait();
            for v in 1..=500 {
                w.apply_batch(ops(v)).unwrap();
            }
        });
        gate.wait();
        for _ in 0..500 {
            let mut idx = None;
            let page = r
                .ordered()
                .page(
                    (Excluded(&root), Included(&end)),
                    None,
                    size(512),
                    |k, e| {
                        assert!(root.contains(k.network()));
                        assert_eq!(*idx.get_or_insert(e.next_hop.index), e.next_hop.index);
                    },
                )
                .unwrap();
            assert_eq!((page.count, page.last_key), (256, Some(end)));
        }
    });
    assert_eq!(r.ordered().version().unwrap(), 257 * 501);
}
