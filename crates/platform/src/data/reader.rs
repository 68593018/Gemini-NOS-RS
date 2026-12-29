//! Cached read capabilities. No directory, backend downcast or extra lock on reads.
//! All visitors run synchronously under one read lock. Do not block, await,
//! re-enter the table or mutate data through interior mutability.
use super::{
    Bounds, OrderedStorage, Poisoned, PrefixStorage, PublicSubscription, ReadHandle, Storage,
    TableSpec,
};
use nos_contract::PrefixKey;
use std::{
    hash::Hash,
    num::NonZeroUsize,
    ops::{Bound::*, Deref},
    sync::Arc,
};

type Visit<'a, S> = dyn FnMut(&<S as TableSpec>::Key, &<S as TableSpec>::Entry) + 'a;
type Hit<'a, S> = dyn FnMut(Option<(&<S as TableSpec>::Key, &<S as TableSpec>::Entry)>) + 'a;

trait Basic<S: TableSpec>: Send + Sync {
    fn entry(&self, key: &S::Key, visit: &mut dyn FnMut(Option<&S::Entry>))
    -> Result<(), Poisoned>;
    fn all(&self, visit: &mut Visit<'_, S>) -> Result<u64, Poisoned>;
    fn version(&self) -> Result<u64, Poisoned>;
    fn len(&self) -> Result<usize, Poisoned>;
    fn subscribe(&self, cap: NonZeroUsize) -> Result<PublicSubscription<S>, Poisoned>;
}

impl<S, B> Basic<S> for ReadHandle<S, B>
where
    S: TableSpec + 'static,
    S::Key: Clone + Eq + Hash + Send + Sync,
    B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
{
    fn entry(
        &self,
        key: &S::Key,
        visit: &mut dyn FnMut(Option<&S::Entry>),
    ) -> Result<(), Poisoned> {
        self.with_entry(key, visit)
    }
    fn all(&self, visit: &mut Visit<'_, S>) -> Result<u64, Poisoned> {
        self.with_all(visit)
    }
    fn version(&self) -> Result<u64, Poisoned> {
        ReadHandle::version(self)
    }
    fn len(&self) -> Result<usize, Poisoned> {
        ReadHandle::len(self)
    }
    fn subscribe(&self, cap: NonZeroUsize) -> Result<PublicSubscription<S>, Poisoned> {
        self.subscribe(cap).map(PublicSubscription::new)
    }
}

/// Read-only capability. Callbacks must be short, nonblocking and non-reentrant.
/// Return only independently owned results. A table entry must be logically
/// immutable while shared, including through Arc or other interior pointers.
pub struct Reader<S: TableSpec>(Arc<dyn Basic<S>>);
impl<S: TableSpec> Clone for Reader<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<S: TableSpec> Reader<S> {
    pub(super) fn new<B>(r: Arc<ReadHandle<S, B>>) -> Self
    where
        S: 'static,
        S::Key: Clone + Eq + Hash + Send + Sync,
        B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        Self(r)
    }
    pub fn with_entry<R>(
        &self,
        key: &S::Key,
        f: impl FnOnce(Option<&S::Entry>) -> R,
    ) -> Result<R, Poisoned> {
        let mut f = Some(f);
        let mut result = None;
        self.0
            .entry(key, &mut |v| result = Some(f.take().unwrap()(v)))?;
        Ok(result.expect("one callback even on a miss"))
    }
    pub fn get_cloned(&self, key: &S::Key) -> Result<Option<S::Entry>, Poisoned>
    where
        S::Entry: Clone,
    {
        self.with_entry(key, |v| v.cloned())
    }
    pub fn with_all(&self, mut visit: impl FnMut(&S::Key, &S::Entry)) -> Result<u64, Poisoned> {
        self.0.all(&mut visit)
    }
    pub fn version(&self) -> Result<u64, Poisoned> {
        self.0.version()
    }
    pub fn len(&self) -> Result<usize, Poisoned> {
        self.0.len()
    }
    pub fn is_empty(&self) -> Result<bool, Poisoned> {
        Ok(self.len()? == 0)
    }
    pub fn subscribe(&self, capacity: NonZeroUsize) -> Result<PublicSubscription<S>, Poisoned> {
        self.0.subscribe(capacity)
    }
}

/// A weakly consistent page. Resume strictly after last_key. A full page
/// need not have a successor. An empty page has no last_key.
#[derive(Debug, PartialEq, Eq)]
pub struct Page<K> {
    pub count: usize,
    pub last_key: Option<K>,
}

trait Ordered<S: TableSpec>: Send + Sync {
    fn range(
        &self,
        bounds: Bounds<'_, S::Key>,
        limit: usize,
        visit: &mut Visit<'_, S>,
    ) -> Result<usize, Poisoned>;
    fn locate(&self, key: &S::Key, strict: bool, visit: &mut Hit<'_, S>) -> Result<(), Poisoned>;
}

impl<S, B> Ordered<S> for ReadHandle<S, B>
where
    S: TableSpec,
    S::Key: Ord + Send + Sync,
    B: OrderedStorage<Key = S::Key, Entry = S::Entry> + Send + Sync,
{
    fn range(
        &self,
        bounds: Bounds<'_, S::Key>,
        limit: usize,
        visit: &mut Visit<'_, S>,
    ) -> Result<usize, Poisoned> {
        let state = self.read()?;
        let empty = match bounds {
            (Included(a), Included(b)) => a > b,
            (Included(a) | Excluded(a), Included(b) | Excluded(b)) => a >= b,
            _ => false,
        };
        if empty {
            return Ok(0);
        }
        let mut count = 0;
        for (key, value) in state.table.storage.range(bounds).take(limit) {
            visit(key, value);
            count += 1;
        }
        Ok(count)
    }
    fn locate(&self, key: &S::Key, strict: bool, visit: &mut Hit<'_, S>) -> Result<(), Poisoned> {
        let state = self.read()?;
        let b = &state.table.storage;
        visit(if strict { b.next(key) } else { b.seek(key) });
        Ok(())
    }
}

/// Exact and ordered queries backed by the owner's selected index.
pub struct OrderedReader<S: TableSpec>(Reader<S>, Arc<dyn Ordered<S>>);
impl<S: TableSpec> Clone for OrderedReader<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), self.1.clone())
    }
}
impl<S: TableSpec> Deref for OrderedReader<S> {
    type Target = Reader<S>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<S: TableSpec<Key: Ord>> OrderedReader<S> {
    pub(super) fn new<B>(basic: Reader<S>, r: Arc<ReadHandle<S, B>>) -> Self
    where
        S: 'static,
        S::Key: Send + Sync,
        B: OrderedStorage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        Self(basic, r)
    }
    pub fn range(
        &self,
        bounds: Bounds<'_, S::Key>,
        limit: NonZeroUsize,
        mut visit: impl FnMut(&S::Key, &S::Entry),
    ) -> Result<usize, Poisoned> {
        self.1.range(bounds, limit.get(), &mut visit)
    }
    /// First key >= key. Visit once with None if there is no match.
    pub fn seek(
        &self,
        key: &S::Key,
        mut visit: impl FnMut(Option<(&S::Key, &S::Entry)>),
    ) -> Result<(), Poisoned> {
        self.1.locate(key, false, &mut visit)
    }
    /// First key > key, including when the key was removed.
    pub fn next(
        &self,
        key: &S::Key,
        mut visit: impl FnMut(Option<(&S::Key, &S::Entry)>),
    ) -> Result<(), Poisoned> {
        self.1.locate(key, true, &mut visit)
    }
    /// Intersect the requested interval with (last_key, +infinity).
    pub fn page(
        &self,
        bounds: Bounds<'_, S::Key>,
        last_key: Option<&S::Key>,
        size: NonZeroUsize,
        mut visit: impl FnMut(&S::Key, &S::Entry),
    ) -> Result<Page<S::Key>, Poisoned>
    where
        S::Key: Clone,
    {
        let lower = match (bounds.0, last_key) {
            (Included(k) | Excluded(k), Some(last)) if k > last => bounds.0,
            (_, Some(last)) => Excluded(last),
            (_, None) => bounds.0,
        };
        let mut last = None;
        let count = self.range((lower, bounds.1), size, |k, v| {
            visit(k, v);
            last = Some(k.clone());
        })?;
        Ok(Page {
            count,
            last_key: last,
        })
    }
}

trait Prefix<S: TableSpec>: Send + Sync {
    fn lookup(&self, key: &S::Key, parent: bool, visit: &mut Hit<'_, S>) -> Result<(), Poisoned>;
    fn relatives(&self, key: &S::Key, up: bool, visit: &mut Visit<'_, S>) -> Result<(), Poisoned>;
}
impl<S, B> Prefix<S> for ReadHandle<S, B>
where
    S: TableSpec,
    S::Key: PrefixKey + Send + Sync,
    B: PrefixStorage<Key = S::Key, Entry = S::Entry> + Send + Sync,
{
    fn lookup(&self, key: &S::Key, parent: bool, visit: &mut Hit<'_, S>) -> Result<(), Poisoned> {
        let state = self.read()?;
        let b = &state.table.storage;
        visit(if parent {
            b.parent(key)
        } else {
            b.longest_match(key)
        });
        Ok(())
    }
    fn relatives(&self, key: &S::Key, up: bool, visit: &mut Visit<'_, S>) -> Result<(), Poisoned> {
        let state = self.read()?;
        let b = &state.table.storage;
        if up {
            for (k, v) in b.ancestors(key) {
                visit(k, v);
            }
        } else {
            for (k, v) in b.descendants(key) {
                visit(k, v);
            }
        }
        Ok(())
    }
}

/// Exact and indexed prefix queries. See PrefixStorage for inclusion rules.
pub struct PrefixReader<S: TableSpec>(Reader<S>, Arc<dyn Prefix<S>>);
impl<S: TableSpec> Clone for PrefixReader<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone(), self.1.clone())
    }
}
impl<S: TableSpec> Deref for PrefixReader<S> {
    type Target = Reader<S>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<S: TableSpec<Key: PrefixKey>> PrefixReader<S> {
    pub(super) fn new<B>(basic: Reader<S>, r: Arc<ReadHandle<S, B>>) -> Self
    where
        S: 'static,
        S::Key: Send + Sync,
        B: PrefixStorage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        Self(basic, r)
    }
    pub fn longest_match(
        &self,
        key: &S::Key,
        mut visit: impl FnMut(Option<(&S::Key, &S::Entry)>),
    ) -> Result<(), Poisoned> {
        self.1.lookup(key, false, &mut visit)
    }
    pub fn parent(
        &self,
        key: &S::Key,
        mut visit: impl FnMut(Option<(&S::Key, &S::Entry)>),
    ) -> Result<(), Poisoned> {
        self.1.lookup(key, true, &mut visit)
    }
    pub fn ancestors(
        &self,
        key: &S::Key,
        mut visit: impl FnMut(&S::Key, &S::Entry),
    ) -> Result<(), Poisoned> {
        self.1.relatives(key, true, &mut visit)
    }
    pub fn descendants(
        &self,
        key: &S::Key,
        mut visit: impl FnMut(&S::Key, &S::Entry),
    ) -> Result<(), Poisoned> {
        self.1.relatives(key, false, &mut visit)
    }
}
