//! Erase the backend once. Never put writers or untyped values in the directory.
use crate::core::*;
use std::{
    any::{Any, TypeId},
    collections::{BTreeMap, HashMap},
    hash::Hash,
    num::NonZeroUsize,
    ops::Bound::{Excluded, Included, Unbounded},
    sync::{Arc, Weak},
};

pub trait Read<S: TableSpec>: Send + Sync {
    fn visit(&self, key: &S::Key, f: &mut dyn FnMut(Option<&S::Entry>)) -> Result<(), Poisoned>;
    fn subscribe(&self, n: NonZeroUsize) -> Result<Subscription<S>, Poisoned>;
}
pub type Reader<S> = Arc<dyn Read<S>>;
impl<S: TableSpec> dyn Read<S> {
    /// Short synchronous projection only. Never block or re-enter this table.
    pub fn with_entry<R>(
        &self,
        key: &S::Key,
        mut f: impl FnMut(Option<&S::Entry>) -> R,
    ) -> Result<R, Poisoned> {
        let mut out = None;
        self.visit(key, &mut |entry| out = Some(f(entry)))?;
        Ok(out.expect("visitor called once"))
    }
    pub fn get(&self, key: &S::Key) -> Result<Option<S::Entry>, Poisoned>
    where
        S::Entry: Clone,
    {
        self.with_entry(key, |v| v.cloned())
    }
}
impl<S: TableSpec + 'static, B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static>
    Read<S> for ReadHandle<S, B>
where
    S::Key: Send + 'static,
{
    fn visit(&self, key: &S::Key, f: &mut dyn FnMut(Option<&S::Entry>)) -> Result<(), Poisoned> {
        self.with_entry(key, f)
    }
    fn subscribe(&self, n: NonZeroUsize) -> Result<Subscription<S>, Poisoned> {
        self.subscribe(n)
    }
}

pub trait PrefixStorage: Storage {
    fn lpm(&self, key: &Self::Key) -> Option<&Self::Entry>;
    fn parent(&self, key: &Self::Key) -> Option<&Self::Entry>;
    fn children(&self, key: &Self::Key) -> impl Iterator<Item = (&Self::Key, &Self::Entry)>;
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
        self.0.inspect(|b, v| {
            let mut f = f;
            for (k, e) in &b.0 {
                f(k, e)
            }
            v
        })
    }
    pub fn range<R>(
        &self,
        lower: std::ops::Bound<&S::Key>,
        upper: std::ops::Bound<&S::Key>,
        limit: NonZeroUsize,
        mut project: impl FnMut(&S::Key, &S::Entry) -> R,
    ) -> Result<Vec<R>, Poisoned> {
        self.0.inspect(|b, _| {
            b.0.range((lower, upper))
                .take(limit.get())
                .map(|(k, v)| project(k, v))
                .collect()
        })
    }
    pub fn page<R>(
        &self,
        last: Option<&S::Key>,
        limit: NonZeroUsize,
        project: impl FnMut(&S::Key, &S::Entry) -> R,
    ) -> Result<Vec<R>, Poisoned> {
        self.range(last.map_or(Unbounded, Excluded), Unbounded, limit, project)
    }
    pub fn seek(&self, key: &S::Key) -> Result<Option<S::Key>, Poisoned>
    where
        S::Key: Clone,
    {
        Ok(self
            .range(Included(key), Unbounded, NonZeroUsize::MIN, |k, _| {
                k.clone()
            })?
            .pop())
    }
    pub fn next(&self, key: &S::Key) -> Result<Option<S::Key>, Poisoned>
    where
        S::Key: Clone,
    {
        Ok(self
            .page(Some(key), NonZeroUsize::MIN, |k, _| k.clone())?
            .pop())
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
        let (writer, r) = share::<S, B>(b);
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
        B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync + 'static,
    {
        self.register::<S, B>(b, |_| None)
    }
    pub fn create_ordered<S>(&mut self) -> Result<OrderedWriter<S>, Error>
    where
        S: TableSpec + 'static,
        S::Key: Ord + Clone + Hash + Send + Sync + 'static,
        S::Entry: Send + Sync + 'static,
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

/// Public API compile-time boundaries.
///
/// ```compile_fail,E0599
/// use lab_platform::core::{TableSpec,WriteHandle};
/// fn duplicate<S:TableSpec>(w:WriteHandle<S>){let _=w.clone();}
/// ```
/// ```compile_fail,E0277
/// use lab_platform::{core::{TableSpec,WriteHandle},data::Reader};
/// fn elevate<S:TableSpec>(r:Reader<S>)->WriteHandle<S>{r.into()}
/// ```
/// ```compile_fail,E0599
/// use lab_platform::data::Prepared;
/// fn fetch(p:Prepared){p.writer();}
/// ```
/// ```compile_fail,E0599
/// use lab_platform::{core::TableSpec,data::Reader};
/// fn write<S:TableSpec<Key=u32,Entry=u32>>(r:Reader<S>){r.upsert(1,2);}
/// ```
/// ```compile_fail,E0277
/// use lab_platform::data::Tables;
/// fn private(d:&mut Tables){d.require::<std::collections::HashMap<u32,u32>>();}
/// ```
/// ```compile_fail,E0599
/// use lab_platform::data::Prepared;
/// fn frozen(mut p:Prepared){p.create_ordered::<()>();}
/// ```
/// ```compile_fail
/// use lab_platform::{core::TableSpec,data::Reader};
/// fn escape<S:TableSpec<Key=u32,Entry=String>+'static>(r:&Reader<S>)->&String{
///     r.with_entry(&1,|e|e.unwrap()).unwrap()
/// }
/// ```
/// ```compile_fail
/// use lab_platform::{core::TableSpec,data::Reader};
/// async fn hold<S:TableSpec<Key=u32,Entry=String>+'static>(r:Reader<S>){
///     r.with_entry(&1,|e|async move{tokio::task::yield_now().await;e.unwrap().len()}).unwrap().await;
/// }
/// ```
/// ```compile_fail,E0277
/// use lab_platform::data::{PrefixStorage,Tree};
/// fn requires_prefix<T:PrefixStorage>(){}
/// requires_prefix::<Tree<u32,u32>>();
/// ```
#[doc(hidden)]
pub struct Boundaries;
