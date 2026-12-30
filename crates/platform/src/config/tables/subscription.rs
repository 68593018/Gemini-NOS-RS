//! Only effective transaction plans feed these slots. The Data Core writer
//! also sees speculative writes and undo, so its cursor cannot be forwarded.
use super::*;
use crate::data::SubscriptionUpdate;
use std::{
    collections::HashSet,
    num::NonZeroUsize,
    sync::{
        Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::Notify;

type RowVisitor<'a, S> =
    dyn FnMut(&<S as TableSpec>::Key, Option<&<S as TableSpec>::Entry>) + Send + 'a;
struct Batch<K> {
    version: u64,
    keys: HashSet<K>,
}
struct Slot<K> {
    pending: Mutex<Option<Batch<K>>>,
    capacity: usize,
    notify: Notify,
}
trait Listener: Any + Send + Sync {
    fn wake(&self);
}
impl<K: Send + Sync + 'static> Listener for Slot<K> {
    fn wake(&self) {
        self.notify.notify_one()
    }
}

#[derive(Default)]
pub(super) struct Wake(Vec<Arc<dyn Listener>>);
impl Wake {
    pub(super) fn send(self) {
        for slot in self.0 {
            slot.wake();
        }
    }
}

#[derive(Default)]
pub(super) struct Subscribers {
    tables: Mutex<HashMap<TypeId, Vec<Weak<dyn Listener>>>>,
    active: AtomicBool,
    closed: AtomicBool,
}
impl Subscribers {
    pub(super) fn active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    // Called after the last writer disappears or the boundary fails.
    pub(super) fn close(&self) {
        let tables = {
            let mut tables = self.tables.lock().unwrap_or_else(|e| e.into_inner());
            self.closed.store(true, Ordering::Release);
            std::mem::take(&mut *tables)
        };
        for slot in tables.into_values().flatten().filter_map(|w| w.upgrade()) {
            slot.wake();
        }
    }

    pub(super) fn record<'a, S>(
        &self,
        version: u64,
        keys: impl Iterator<Item = &'a S::Key> + Clone,
        wake: &mut Wake,
    ) where
        S: TableSpec<Key: Clone + Hash + Eq> + 'static,
    {
        let start = wake.0.len();
        {
            let tables = self.tables.lock().unwrap();
            let Some(slots) = tables.get(&TypeId::of::<S>()) else {
                return;
            };
            wake.0.extend(slots.iter().filter_map(Weak::upgrade));
        }
        for listener in &wake.0[start..] {
            let slot = (listener.as_ref() as &dyn Any)
                .downcast_ref::<Slot<S::Key>>()
                .expect("registered key");
            let mut pending = slot.pending.lock().unwrap();
            let Some(batch) = pending.as_mut() else {
                continue;
            };
            batch.version = version;
            for key in keys.clone() {
                if batch.keys.contains(key) {
                    continue;
                }
                if batch.keys.len() == slot.capacity || batch.keys.try_reserve(1).is_err() {
                    *pending = None;
                    break;
                }
                batch.keys.insert(key.clone());
            }
        }
    }
}
impl Drop for ConfigCenter {
    fn drop(&mut self) {
        self.instance.subscribers.close();
    }
}

/// Single consumer bound to the issuing instance and table. Drop unregisters.
pub struct ConfigSubscription<S: TableSpec> {
    instance: Arc<Boundary>,
    reader: Reader<S>,
    slot: Arc<Slot<S::Key>>,
    spec: TypeId,
}
impl<S: TableSpec<Key: Send + Sync> + 'static> ConfigTable<S> {
    /// Capacity counts distinct changed keys. Start with a full resync.
    pub fn subscribe(&self, capacity: NonZeroUsize) -> Result<ConfigSubscription<S>, ConfigError> {
        self.instance.read(|_| {
            let subs = &self.instance.subscribers;
            let slot = Arc::new(Slot {
                pending: Mutex::new(None),
                capacity: capacity.get(),
                notify: Notify::new(),
            });
            let spec = TypeId::of::<S>();
            let mut tables = subs.tables.lock().unwrap();
            if subs.closed.load(Ordering::Acquire) {
                return Err(ConfigError::Unavailable);
            }
            let listener: Arc<dyn Listener> = slot.clone();
            tables
                .entry(spec)
                .or_default()
                .push(Arc::downgrade(&listener));
            subs.active.store(true, Ordering::Relaxed);
            Ok(ConfigSubscription {
                instance: self.instance.clone(),
                reader: self.reader.clone(),
                slot,
                spec,
            })
        })
    }
}
impl<S: TableSpec> Drop for ConfigSubscription<S> {
    fn drop(&mut self) {
        let subs = &self.instance.subscribers;
        let mut tables = subs.tables.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slots) = tables.get_mut(&self.spec) {
            slots.retain(|w| !std::ptr::addr_eq(w.as_ptr(), Arc::as_ptr(&self.slot)));
            if slots.is_empty() {
                tables.remove(&self.spec);
            }
            subs.active.store(!tables.is_empty(), Ordering::Relaxed);
        }
    }
}
impl<S: TableSpec> ConfigSubscription<S> {
    /// Visit borrowed Running under one transaction read lock. Do not block
    /// or re-enter. A visitor error leaves the previous cursor untouched.
    pub fn resync(
        &mut self,
        mut visit: impl FnMut(&S::Key, &S::Entry) -> Result<(), ConfigError>,
    ) -> Result<u64, ConfigError> {
        self.instance.read(|view| {
            let mut result = Ok(());
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.reader.with_all(|k, v| {
                    if result.is_ok() {
                        result = visit(k, v);
                    }
                })
            }))
            .map_err(|_| self.instance.fail(ConfigError::Panicked))?
            .map_err(|_| self.instance.fail(ConfigError::Poisoned))?;
            result?;
            let version = view.version();
            self.slot.pending.lock().unwrap().replace(Batch {
                version,
                keys: HashSet::new(),
            });
            Ok(version)
        })
    }

    /// Cancellation safe. Returning Changes acknowledges those keys. Read
    /// the current Running, which may already be newer than this batch.
    pub async fn next(&mut self) -> Result<SubscriptionUpdate<S::Key>, ConfigError> {
        self.receive(None).await
    }

    /// Read only changed rows under the same revision as acknowledgement.
    /// The visitor updates local input state synchronously. No I/O or re-entry.
    pub async fn next_with(
        &mut self,
        mut visit: impl FnMut(&S::Key, Option<&S::Entry>) + Send,
    ) -> Result<SubscriptionUpdate<S::Key>, ConfigError> {
        self.receive(Some(&mut visit)).await
    }
    async fn receive(
        &mut self,
        mut visit: Option<&mut RowVisitor<'_, S>>,
    ) -> Result<SubscriptionUpdate<S::Key>, ConfigError> {
        loop {
            let update = self.instance.read(|_| {
                let mut pending = self.slot.pending.lock().unwrap();
                Ok(match pending.as_mut() {
                    None => Some(SubscriptionUpdate::ResyncRequired),
                    Some(batch) if !batch.keys.is_empty() => {
                        if let Some(f) = visit.as_mut() {
                            for key in &batch.keys {
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    self.reader.with_entry(key, |value| f(key, value))
                                }))
                                .map_err(|_| self.instance.fail(ConfigError::Panicked))?
                                .map_err(|_| self.instance.fail(ConfigError::Poisoned))?;
                            }
                        }
                        Some(SubscriptionUpdate::Changes {
                            version: batch.version,
                            keys: std::mem::take(&mut batch.keys),
                        })
                    }
                    Some(_) if self.instance.subscribers.closed.load(Ordering::Acquire) => {
                        Some(SubscriptionUpdate::Closed)
                    }
                    Some(_) => None,
                })
            })?;
            if let Some(update) = update {
                return Ok(update);
            }
            // One waiter per slot. notify_one stores a permit across this gap.
            self.slot.notify.notified().await;
        }
    }
}
