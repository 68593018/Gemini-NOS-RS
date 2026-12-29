//! Minimal single-write subset of M1. One lock covers data, version and
//! acknowledgements. Subscriptions erase the table, never the wait future.
use SubscriptionUpdate::*;
pub use nos_platform::data::{Poisoned, Storage, SubscriptionUpdate, Table, TableSpec};
use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
    num::NonZeroUsize,
    sync::{Arc, Mutex, RwLock, Weak},
};
use tokio::sync::Notify;

struct Slot<K> {
    pending: Mutex<Option<HashSet<K>>>,
    capacity: usize,
    notify: Notify,
}
struct State<K, B> {
    storage: B,
    version: u64,
    closed: bool,
    slots: Vec<Weak<Slot<K>>>,
}
type Shared<S, B> = Arc<RwLock<State<<S as TableSpec>::Key, B>>>;
pub struct WriteHandle<S: TableSpec, B = HashMap<<S as TableSpec>::Key, <S as TableSpec>::Entry>>(
    Shared<S, B>,
);
pub struct ReadHandle<S: TableSpec, B = HashMap<<S as TableSpec>::Key, <S as TableSpec>::Entry>>(
    Shared<S, B>,
);
impl<S: TableSpec, B> Clone for ReadHandle<S, B> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
pub fn share<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>>(
    storage: B,
) -> (WriteHandle<S, B>, ReadHandle<S, B>) {
    let state = Arc::new(RwLock::new(State {
        storage,
        version: 0,
        closed: false,
        slots: Vec::new(),
    }));
    (WriteHandle(state.clone()), ReadHandle(state))
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> WriteHandle<S, B>
where
    S::Key: Clone + Hash + Eq,
{
    pub fn upsert(&mut self, key: S::Key, value: S::Entry) -> Result<Option<S::Entry>, Poisoned> {
        self.change(&key, |b| (b.insert(key.clone(), value), true))
    }
    pub fn remove(&mut self, key: &S::Key) -> Result<Option<S::Entry>, Poisoned> {
        self.change(key, |b| {
            let old = b.remove(key);
            let changed = old.is_some();
            (old, changed)
        })
    }
    fn change<R>(
        &mut self,
        key: &S::Key,
        apply: impl FnOnce(&mut B) -> (R, bool),
    ) -> Result<R, Poisoned> {
        let mut s = self.0.write().map_err(|_| Poisoned)?;
        let (result, changed) = apply(&mut s.storage);
        if !changed {
            return Ok(result);
        }
        s.version = s.version.wrapping_add(1);
        let wrapped = s.version == 0;
        let mut wake = Vec::new();
        s.slots.retain(|weak| {
            let Some(slot) = weak.upgrade() else {
                return false;
            };
            {
                let mut pending = slot.pending.lock().unwrap();
                if let Some(keys) = pending.as_mut()
                    && (wrapped || (keys.len() == slot.capacity && !keys.contains(key)))
                {
                    *pending = None;
                } else if let Some(keys) = pending.as_mut() {
                    keys.insert(key.clone());
                }
            }
            wake.push(slot);
            true
        });
        drop(s);
        for slot in wake {
            slot.notify.notify_one()
        }
        Ok(result)
    }
}
impl<S: TableSpec, B> Drop for WriteHandle<S, B> {
    fn drop(&mut self) {
        let mut s = self.0.write().unwrap_or_else(|e| e.into_inner());
        s.closed = true;
        let slots = std::mem::take(&mut s.slots);
        drop(s);
        for slot in slots.into_iter().filter_map(|w| w.upgrade()) {
            slot.notify.notify_one()
        }
    }
}

pub(crate) type Visit<'a, S> = dyn FnMut(&<S as TableSpec>::Key, &<S as TableSpec>::Entry) + 'a;
trait Source<S: TableSpec>: Send + Sync {
    fn snapshot(&self, slot: &Slot<S::Key>, visit: &mut Visit<'_, S>) -> Result<u64, Poisoned>;
    fn take(&self, slot: &Slot<S::Key>) -> Result<Option<SubscriptionUpdate<S::Key>>, Poisoned>;
}
pub struct Subscription<S: TableSpec> {
    source: Arc<dyn Source<S>>,
    slot: Arc<Slot<S::Key>>,
}
impl<S: TableSpec> Subscription<S> {
    pub fn resync(&mut self, visit: &mut Visit<'_, S>) -> Result<u64, Poisoned> {
        self.source.snapshot(&self.slot, visit)
    }
    pub async fn next(&mut self) -> Result<SubscriptionUpdate<S::Key>, Poisoned> {
        loop {
            if let Some(update) = self.source.take(&self.slot)? {
                return Ok(update);
            }
            self.slot.notify.notified().await;
        }
    }
}
impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> ReadHandle<S, B> {
    pub(crate) fn inspect<R>(&self, f: impl FnOnce(&B, u64) -> R) -> Result<R, Poisoned> {
        let s = self.0.read().map_err(|_| Poisoned)?;
        Ok(f(&s.storage, s.version))
    }
    pub fn with_entry<R>(
        &self,
        key: &S::Key,
        f: impl FnOnce(Option<&S::Entry>) -> R,
    ) -> Result<R, Poisoned> {
        self.inspect(|b, _| f(b.get(key)))
    }
    pub fn subscribe(&self, n: NonZeroUsize) -> Result<Subscription<S>, Poisoned>
    where
        S: 'static,
        S::Key: Send + 'static,
        B: Send + Sync + 'static,
    {
        let slot = Arc::new(Slot {
            pending: Mutex::new(None),
            capacity: n.get(),
            notify: Notify::new(),
        });
        let mut s = self.0.write().map_err(|_| Poisoned)?;
        s.slots.retain(|w| w.strong_count() > 0);
        s.slots.push(Arc::downgrade(&slot));
        Ok(Subscription {
            source: self.0.clone(),
            slot,
        })
    }
}
impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry> + Send + Sync> Source<S>
    for RwLock<State<S::Key, B>>
where
    S::Key: Send,
{
    fn snapshot(&self, slot: &Slot<S::Key>, visit: &mut Visit<'_, S>) -> Result<u64, Poisoned> {
        let state = self.read().map_err(|_| Poisoned)?;
        for (k, v) in state.storage.iter() {
            visit(k, v)
        }
        // Reset pending only after visiting the whole snapshot, under the same read lock.
        *slot.pending.lock().map_err(|_| Poisoned)? = Some(HashSet::new());
        Ok(state.version)
    }
    fn take(&self, slot: &Slot<S::Key>) -> Result<Option<SubscriptionUpdate<S::Key>>, Poisoned> {
        let s = self.read().map_err(|_| Poisoned)?;
        let mut pending = slot.pending.lock().map_err(|_| Poisoned)?;
        Ok(match pending.as_mut() {
            None => Some(ResyncRequired),
            Some(keys) if !keys.is_empty() => Some(Changes {
                keys: std::mem::take(keys),
                version: s.version,
            }),
            Some(_) if s.closed => Some(Closed),
            Some(_) => None,
        })
    }
}
