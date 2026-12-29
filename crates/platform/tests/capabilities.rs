//! Test-only indexes. Ordered and prefix support can each be absent.
use nos_contract::PrefixKey;
use nos_platform::data::*;
use std::{collections::BTreeMap, num::NonZeroUsize, ops::Bound::*};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
struct Net<const W: u16>(u128, u16);
impl<const W: u16> Net<W> {
    fn new(bits: u128, len: u16) -> Self {
        let k = Self(bits, len);
        assert!(k.is_canonical());
        k
    }
    fn ancestor(self, len: u16) -> Self {
        Self(
            self.0 & u128::MAX.checked_shl(u32::from(W - len)).unwrap_or(0),
            len,
        )
    }
}
impl<const W: u16> PrefixKey for Net<W> {
    const MAX_BITS: u16 = W;
    fn prefix_len(&self) -> u16 {
        self.1
    }
    fn bit_at(&self, index: u16) -> Option<bool> {
        (index < W).then(|| self.0 & (1 << (W - index - 1)) != 0)
    }
}
struct Routes<const W: u16>;
#[derive(Debug)]
struct Value(u32); // deliberately not Clone
impl<const W: u16> TableSpec for Routes<W> {
    type Key = Net<W>;
    type Entry = Value;
    const NAME: &'static str = "routes";
}

struct Index<const W: u16, const ORDERED: bool, const PREFIX: bool>(BTreeMap<Net<W>, Value>);
impl<const W: u16, const O: bool, const P: bool> Storage for Index<W, O, P> {
    type Key = Net<W>;
    type Entry = Value;
    fn get(&self, k: &Net<W>) -> Option<&Value> {
        self.0.get(k)
    }
    fn insert(&mut self, k: Net<W>, v: Value) -> Option<Value> {
        self.0.insert(k, v)
    }
    fn remove(&mut self, k: &Net<W>) -> Option<Value> {
        self.0.remove(k)
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn iter(&self) -> impl Iterator<Item = (&Net<W>, &Value)> {
        self.0.iter()
    }
}
impl<const W: u16, const P: bool> OrderedStorage for Index<W, true, P> {
    fn range<'a>(
        &'a self,
        bounds: Bounds<'_, Net<W>>,
    ) -> impl Iterator<Item = (&'a Net<W>, &'a Value)> + 'a {
        self.0.range::<Net<W>, _>(bounds)
    }
}
impl<const W: u16, const O: bool> PrefixStorage for Index<W, O, true> {
    fn longest_match(&self, k: &Net<W>) -> Option<(&Net<W>, &Value)> {
        (0..=k.1)
            .rev()
            .find_map(|len| self.0.get_key_value(&k.ancestor(len)))
    }
    fn ancestors<'a>(&'a self, k: &'a Net<W>) -> impl Iterator<Item = (&'a Net<W>, &'a Value)> {
        (0..k.1)
            .rev()
            .filter_map(|len| self.0.get_key_value(&k.ancestor(len)))
    }
    fn descendants<'a>(&'a self, k: &'a Net<W>) -> impl Iterator<Item = (&'a Net<W>, &'a Value)> {
        let host = !u128::MAX.checked_shl(u32::from(W - k.1)).unwrap_or(0);
        self.0.range((Excluded(*k), Included(Net(k.0 | host, W))))
    }
}

fn check_prefix<const W: u16>() {
    let mut t = Tables::new();
    let p = t.require_prefix::<Routes<W>>();
    let mut w = t
        .create_prefix::<Routes<W>, _>(Index::<W, false, true>(BTreeMap::new()))
        .unwrap();
    let r = t.prepare().unwrap().reader(&p).unwrap();
    let hi = 1u128 << (W - 1);
    let root = Net::new(0, 0);
    let half = Net::new(hi, 1);
    let exact = Net::new(hi + 1, W);
    let sibling = Net::new(1, W);
    assert_eq!(exact.bit_at(0), Some(true));
    assert_eq!(exact.bit_at(W - 1), Some(true));
    assert_eq!(exact.bit_at(W), None);
    assert_eq!(root.bit_at(u16::MAX), None);
    assert!(!Net::<W>(0, W + 1).is_canonical());
    assert!(!Net::<W>(1, 0).is_canonical());
    assert!(!Net::<W>(hi + 1, 1).is_canonical());
    r.longest_match(&exact, |hit| assert!(hit.is_none()))
        .unwrap();
    for (i, k) in [root, half, exact, sibling].into_iter().enumerate() {
        w.upsert(k, Value(i as u32)).unwrap();
    }
    assert_eq!(r.with_entry(&exact, |v| v.unwrap().0), Ok(2));
    r.longest_match(&exact, |hit| assert_eq!(hit.unwrap().0, &exact))
        .unwrap();
    r.longest_match(&Net::new(hi + 2, W), |hit| {
        assert_eq!(hit.unwrap().0, &half)
    })
    .unwrap();
    r.longest_match(&Net::new(2, W), |hit| assert_eq!(hit.unwrap().0, &root))
        .unwrap();
    r.parent(&exact, |hit| assert_eq!(hit.unwrap().0, &half))
        .unwrap();
    r.parent(&root, |hit| assert!(hit.is_none())).unwrap();
    let mut keys = vec![];
    r.ancestors(&exact, |k, _| keys.push(*k)).unwrap();
    assert_eq!(keys, [half, root]);
    keys.clear();
    r.descendants(&half, |k, _| keys.push(*k)).unwrap();
    assert_eq!(keys, [exact]);
    r.descendants(&exact, |_, _| panic!("leaf")).unwrap();
    keys.clear();
    r.descendants(&root, |k, _| keys.push(*k)).unwrap();
    assert_eq!(keys, [sibling, half, exact]);
    w.remove(&half).unwrap();
    r.parent(&exact, |hit| assert_eq!(hit.unwrap().0, &root))
        .unwrap();
}
#[test]
fn independent_prefix_family_bounds_and_matches() {
    check_prefix::<32>();
    check_prefix::<128>();
}

#[test]
fn ordered_range_seek_next_deleted_cursor_and_gaps() {
    let mut t = Tables::new();
    let mut w = t
        .create_ordered::<Routes<32>, _>(Index::<32, true, false>(BTreeMap::new()))
        .unwrap();
    let req = t.require_ordered::<Routes<32>>();
    let r = t.prepare().unwrap().reader(&req).unwrap();
    let k = |i| Net::new(i, 32);
    for i in [1, 2, 3, 5, 7, 9] {
        w.upsert(k(i), Value(i as u32)).unwrap();
    }
    r.seek(&k(3), |hit| assert_eq!(hit.unwrap().1.0, 3))
        .unwrap();
    r.seek(&k(4), |hit| assert_eq!(hit.unwrap().1.0, 5))
        .unwrap();
    r.next(&k(3), |hit| assert_eq!(hit.unwrap().1.0, 5))
        .unwrap();
    r.next(&k(9), |hit| assert!(hit.is_none())).unwrap();
    let mut rows = vec![];
    let (a, b) = (k(2), k(9));
    let size = NonZeroUsize::new(2).unwrap();
    let range = (Included(&a), Excluded(&b));
    let page = r.page(range, None, size, |_, v| rows.push(v.0)).unwrap();
    assert_eq!(rows, [2, 3]);
    assert_eq!(
        page,
        Page {
            count: 2,
            last_key: Some(k(3))
        }
    );
    w.remove(&k(3)).unwrap();
    w.upsert(k(4), Value(4)).unwrap();
    let page = r
        .page(range, page.last_key.as_ref(), size, |_, v| rows.push(v.0))
        .unwrap();
    assert_eq!(rows, [2, 3, 4, 5]);
    let page = r
        .page(range, page.last_key.as_ref(), size, |_, v| rows.push(v.0))
        .unwrap();
    assert_eq!(
        page,
        Page {
            count: 1,
            last_key: Some(k(7))
        }
    );
    assert_eq!(rows, [2, 3, 4, 5, 7]);
    assert_eq!(
        r.page(range, Some(&b), size, |_, _| panic!())
            .unwrap()
            .count,
        0
    );
    assert_eq!(
        r.page(range, Some(&k(1)), size, |_, _| {})
            .unwrap()
            .last_key,
        Some(k(4))
    );
    assert_eq!(
        r.range((Excluded(&a), Included(&b)), size, |_, _| {}),
        Ok(2)
    );
    assert_eq!(
        r.range((Excluded(&a), Excluded(&a)), size, |_, _| panic!()),
        Ok(0)
    );
    assert_eq!(
        r.range((Included(&b), Included(&a)), size, |_, _| panic!()),
        Ok(0)
    );
    assert_eq!(
        r.range((Included(&b), Included(&b)), size, |_, v| assert_eq!(
            v.0,
            9
        )),
        Ok(1)
    );
    assert_eq!(r.range((Unbounded, Unbounded), size, |_, _| {}), Ok(2));
}

#[test]
fn combined_backend_exposes_same_data_and_version() {
    let mut t = Tables::new();
    let mut w = t
        .create_ordered_prefix::<Routes<32>, _>(Index::<32, true, true>(BTreeMap::new()))
        .unwrap();
    let (basic, order, prefix) = (
        t.require::<Routes<32>>(),
        t.require_ordered::<Routes<32>>(),
        t.require_prefix::<Routes<32>>(),
    );
    let ready = t.prepare().unwrap();
    let (r, o, p) = (
        ready.reader(&basic).unwrap(),
        ready.reader(&order).unwrap(),
        ready.reader(&prefix).unwrap(),
    );
    let key = Net::new(0, 0);
    w.insert(key, Value(7)).unwrap();
    assert_eq!(r.version(), Ok(1));
    assert_eq!(o.version(), p.version());
    o.seek(&key, |hit| assert_eq!(hit.unwrap().1.0, 7)).unwrap();
    p.longest_match(&key, |hit| assert_eq!(hit.unwrap().1.0, 7))
        .unwrap();
    let mut sub = p.subscribe(NonZeroUsize::MIN).unwrap();
    assert_eq!(sub.resync(|k, v| assert_eq!((*k, v.0), (key, 7))), Ok(1));
}

#[test]
fn capabilities_are_not_inferred_or_emulated() {
    let mut t = Tables::new();
    let _w = t.create::<Routes<32>>().unwrap();
    t.require_ordered::<Routes<32>>();
    t.require_prefix::<Routes<32>>();
    assert_eq!(
        t.prepare().err().unwrap(),
        vec![
            DirectoryError::Unsupported("routes", Capability::Ordered),
            DirectoryError::Unsupported("routes", Capability::Prefix)
        ]
    );
    let mut t = Tables::new();
    let _w = t
        .create_prefix::<Routes<32>, _>(Index::<32, false, true>(BTreeMap::new()))
        .unwrap();
    t.require_ordered::<Routes<32>>();
    assert_eq!(
        t.prepare().err().unwrap(),
        [DirectoryError::Unsupported("routes", Capability::Ordered)]
    );
    let mut t = Tables::new();
    let _w = t
        .create_ordered::<Routes<32>, _>(Index::<32, true, false>(BTreeMap::new()))
        .unwrap();
    t.require_prefix::<Routes<32>>();
    assert_eq!(
        t.prepare().err().unwrap(),
        [DirectoryError::Unsupported("routes", Capability::Prefix)]
    );
}
