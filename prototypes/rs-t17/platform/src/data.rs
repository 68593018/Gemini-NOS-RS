//! Erase the backend once. Never put writers or untyped values in the directory.
use nos_platform::data::*;
use std::{
    any::{Any, TypeId},
    collections::{BTreeMap, HashMap},
    hash::Hash,
    num::NonZeroUsize,
    pin::Pin,
    sync::{Arc, Weak},
};

type Visit<'a, S> = dyn FnMut(&<S as TableSpec>::Key, &<S as TableSpec>::Entry) + 'a;
type Next<'a, K> =
    Pin<Box<dyn Future<Output = Result<SubscriptionUpdate<K>, Poisoned>> + Send + 'a>>;

pub trait Updates<S: TableSpec>: Send {
    fn resync(&mut self, visit: &mut Visit<'_, S>) -> Result<u64, Poisoned>;
    fn next(&mut self) -> Next<'_, S::Key>;
}
impl<S, B> Updates<S> for Subscription<S, B>
where
    S: TableSpec + 'static,
    S::Key: Send + 'static,
    B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
{
    fn resync(&mut self, visit: &mut Visit<'_, S>) -> Result<u64, Poisoned> {
        self.resync(visit)
    }
    fn next(&mut self) -> Next<'_, S::Key> {
        Box::pin(self.next())
    }
}

pub trait Read<S: TableSpec>: Send + Sync {
    fn get(&self, key: &S::Key) -> Result<Option<S::Entry>, Poisoned>;
    fn subscribe(&self, capacity: NonZeroUsize) -> Result<Box<dyn Updates<S>>, Poisoned>;
}
pub type Reader<S> = Arc<dyn Read<S>>;

impl<S, B> Read<S> for ReadHandle<S, B>
where
    S: TableSpec + 'static,
    S::Key: Clone + Eq + Hash + Send + 'static,
    S::Entry: Clone,
    B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
{
    fn get(&self, k: &S::Key) -> Result<Option<S::Entry>, Poisoned> {
        self.with_entry(k, |v| v.cloned())
    }
    fn subscribe(&self, n: NonZeroUsize) -> Result<Box<dyn Updates<S>>, Poisoned> {
        Ok(Box::new(self.subscribe(n)?))
    }
}

// Only a tree-backed table can issue this separate capability.
pub type OrderedWriter<S> = WriteHandle<S, Tree<<S as TableSpec>::Key, <S as TableSpec>::Entry>>;
pub struct Ordered<S: TableSpec>(ReadHandle<S, Tree<S::Key, S::Entry>>)
where
    S::Key: Ord;
impl<S: TableSpec> Ordered<S>
where
    S::Key: Ord,
{
    pub fn ascending(&self, f: impl FnMut(&S::Key, &S::Entry)) -> Result<u64, Poisoned> {
        self.0.with_all(f)
    }
}
pub struct Tree<K, V>(BTreeMap<K, V>);
impl<K, V> Default for Tree<K, V> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}
impl<K: Ord, V> Storage for Tree<K, V> {
    type Key = K;
    type Entry = V;
    fn get(&self, k: &K) -> Option<&V> {
        self.0.get(k)
    }
    fn insert(&mut self, k: K, v: V) -> Option<V> {
        self.0.insert(k, v)
    }
    fn remove(&mut self, k: &K) -> Option<V> {
        self.0.remove(k)
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.0.iter()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Duplicate(&'static str),
    NameConflict(&'static str),
    Missing(&'static str),
    WrongInstance,
    Unordered(&'static str),
}
type Erased = Box<dyn Any + Send + Sync>;
struct Slot {
    id: TypeId,
    reader: Erased,
    ordered: Option<Erased>,
}
#[derive(Default)]
pub struct Tables {
    slots: HashMap<&'static str, Slot>,
    instance: Arc<()>,
    needs: Vec<(&'static str, TypeId, bool)>,
}
pub struct Request<S>(Weak<()>, std::marker::PhantomData<fn() -> S>);
/// Only a request checked for ordered traversal can access that capability.
///
/// ```compile_fail,E0308
/// use lab_platform::{core::TableSpec, data::{Prepared, Request}};
/// fn escalate<S: TableSpec + 'static>(data: &Prepared, req: &Request<S>)
/// where S::Key: Ord {
///     let _ = data.ordered::<S>(req);
/// }
/// ```
pub struct OrderedRequest<S>(Request<S>);
pub struct Prepared(Tables);
impl Tables {
    pub fn require<S: TableSpec + 'static>(&mut self) -> Request<S> {
        self.needs.push((S::NAME, TypeId::of::<S>(), false));
        Request(Arc::downgrade(&self.instance), std::marker::PhantomData)
    }
    pub fn require_ordered<S: TableSpec + 'static>(&mut self) -> OrderedRequest<S>
    where
        S::Key: Ord,
    {
        let req = self.require::<S>();
        self.needs.last_mut().unwrap().2 = true;
        OrderedRequest(req)
    }
    fn register<S, B>(
        &mut self,
        b: B,
        ordered: impl FnOnce(ReadHandle<S, B>) -> Option<Erased>,
    ) -> Result<WriteHandle<S, B>, Error>
    where
        S: TableSpec + 'static,
        S::Key: Clone + Eq + Hash + Send + 'static,
        S::Entry: Clone,
        B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        let id = TypeId::of::<S>();
        if let Some(old) = self.slots.get(S::NAME) {
            return Err(if old.id == id {
                Error::Duplicate(S::NAME)
            } else {
                Error::NameConflict(S::NAME)
            });
        }
        let (writer, r) = share_table(Table::<S, B>::with_storage(b));
        let reader: Reader<S> = Arc::new(r.clone());
        self.slots.insert(
            S::NAME,
            Slot {
                id,
                reader: Box::new(reader),
                ordered: ordered(r),
            },
        );
        Ok(writer)
    }
    pub fn create_with<S, B>(&mut self, b: B) -> Result<WriteHandle<S, B>, Error>
    where
        S: TableSpec + 'static,
        S::Key: Clone + Eq + Hash + Send + 'static,
        S::Entry: Clone,
        B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        self.register::<S, B>(b, |_| None)
    }
    pub fn create_ordered<S>(&mut self) -> Result<OrderedWriter<S>, Error>
    where
        S: TableSpec + 'static,
        S::Key: Ord + Clone + Hash + Send + Sync + 'static,
        S::Entry: Clone + Send + Sync + 'static,
    {
        self.register::<S, _>(Tree::default(), |r| {
            Some(Box::new(Arc::new(Ordered::<S>(r))))
        })
    }
    pub fn prepare(self) -> Result<Prepared, Error> {
        for &(name, id, ordered) in &self.needs {
            let slot = self.slots.get(name).ok_or(Error::Missing(name))?;
            if slot.id != id {
                return Err(Error::NameConflict(name));
            }
            if ordered && slot.ordered.is_none() {
                return Err(Error::Unordered(name));
            }
        }
        Ok(Prepared(self))
    }
}
impl Prepared {
    fn slot<S: TableSpec + 'static>(&self, req: &Request<S>) -> Result<&Slot, Error> {
        if !req.0.ptr_eq(&Arc::downgrade(&self.0.instance)) {
            return Err(Error::WrongInstance);
        }
        self.0.slots.get(S::NAME).ok_or(Error::Missing(S::NAME))
    }
    pub fn reader<S: TableSpec + 'static>(&self, req: &Request<S>) -> Result<Reader<S>, Error> {
        self.slot(req)?
            .reader
            .downcast_ref::<Reader<S>>()
            .cloned()
            .ok_or(Error::NameConflict(S::NAME))
    }
    pub fn ordered<S: TableSpec + 'static>(
        &self,
        req: &OrderedRequest<S>,
    ) -> Result<Arc<Ordered<S>>, Error>
    where
        S::Key: Ord,
    {
        self.slot(&req.0)?
            .ordered
            .as_ref()
            .and_then(|v| v.downcast_ref::<Arc<Ordered<S>>>())
            .cloned()
            .ok_or(Error::Unordered(S::NAME))
    }
}
