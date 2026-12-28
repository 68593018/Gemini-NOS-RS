use super::{Poisoned, ReadHandle, Storage, TableSpec};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, Weak};
use tokio::sync::Notify;

/// A state update, not an ordered history of individual writes.
#[derive(Debug)]
pub enum SubscriptionUpdate<K> {
    /// Distinct changed keys in (previous version, version]. Re-read current values.
    Changes {
        /// Unordered keys, including keys that may have been removed.
        keys: HashSet<K>,
        /// Inclusive upper bound of this batch.
        version: u64,
    },
    /// Initial state, capacity overflow or version wrap. Call Subscription::resync.
    ResyncRequired,
    /// The writer has gone and all pending changes have been consumed.
    Closed,
}

struct Slot<K> {
    // None is a sticky resync request. No keys accumulate in this state.
    pending: Mutex<Option<HashSet<K>>>,
    notify: Notify,
    capacity: usize,
    // Only subscription construction needs the extra key bounds.
    clone_key: fn(&K) -> K,
    record: fn(&Self, &[K], bool),
}

impl<K: Clone + Eq + Hash> Slot<K> {
    fn record(&self, changes: &[K], wrapped: bool) {
        #[cfg(any(test, feature = "bench-metrics"))]
        super::metrics::increment(3);
        let mut pending = self
            .pending
            .lock()
            .expect("pending lock failed during write");
        if wrapped {
            *pending = None;
        } else if let Some(keys) = pending.as_mut() {
            for key in changes {
                if keys.contains(key) {
                    continue;
                }
                if keys.len() == self.capacity {
                    *pending = None;
                    break;
                }
                #[cfg(feature = "bench-profile")]
                let growth = (keys.len() == keys.capacity())
                    .then(|| (keys.capacity(), std::time::Instant::now()));
                keys.insert(key.clone());
                #[cfg(feature = "bench-profile")]
                {
                    if let Some((old, start)) = growth
                        && keys.capacity() > old
                    {
                        super::metrics::add(7, start.elapsed().as_nanos() as u64);
                        super::metrics::add(6, 1);
                    }
                    super::metrics::add(5, 1);
                }
            }
        }
    }
}

struct Registry<K> {
    slots: Vec<Weak<Slot<K>>>,
    closed: bool,
}

// No key operations, user callbacks or wakeups run under the registry mutex.
pub(super) struct Subscribers<K> {
    registry: Mutex<Registry<K>>,
}

impl<K> Subscribers<K> {
    pub(super) fn new() -> Self {
        Self {
            registry: Mutex::new(Registry {
                slots: Vec::new(),
                closed: false,
            }),
        }
    }

    pub(super) fn batch(&self) -> Result<Batch<K>, Poisoned> {
        #[cfg(any(test, feature = "bench-metrics"))]
        super::metrics::increment(2);
        let registry = self.registry.lock().map_err(|_| Poisoned)?;
        Ok(Batch {
            slots: registry.slots.iter().filter_map(Weak::upgrade).collect(),
            wake: false,
        })
    }

    pub(super) fn close(&self) {
        let slots = {
            // Cleanup must also wake waiters on an already poisoned registry.
            let mut registry = self.registry.lock().unwrap_or_else(|e| e.into_inner());
            registry.closed = true;
            std::mem::take(&mut registry.slots)
        };
        for slot in slots.into_iter().filter_map(|weak| weak.upgrade()) {
            slot.notify.notify_one();
        }
    }
}

// Kept alive across the write. On unwind, wake even if publication never began.
pub(super) struct Batch<K> {
    slots: Vec<Arc<Slot<K>>>,
    wake: bool,
}

impl<K> Batch<K> {
    pub(super) fn save_key(&self, key: &K) -> Option<K> {
        self.slots.first().map(|slot| (slot.clone_key)(key))
    }

    pub(super) fn publish(&mut self, changes: &[K], wrapped: bool) {
        #[cfg(feature = "bench-profile")]
        let publish = std::time::Instant::now();
        if !changes.is_empty() {
            for slot in &self.slots {
                (slot.record)(slot, changes, wrapped);
            }
            self.wake = true;
        }
        #[cfg(feature = "bench-profile")]
        super::metrics::add(3, publish.elapsed().as_nanos() as u64);
    }
}

impl<K> Drop for Batch<K> {
    fn drop(&mut self) {
        #[cfg(feature = "bench-profile")]
        let notify = std::time::Instant::now();
        if self.wake || std::thread::panicking() {
            for slot in &self.slots {
                #[cfg(any(test, feature = "bench-metrics"))]
                super::metrics::increment(4);
                slot.notify.notify_one();
            }
        }
        #[cfg(feature = "bench-profile")]
        super::metrics::add(4, notify.elapsed().as_nanos() as u64);
    }
}

/// Single-consumer subscription. Drop to unregister and release the pending set.
pub struct Subscription<S: TableSpec, B = HashMap<<S as TableSpec>::Key, <S as TableSpec>::Entry>>
where
    B: Storage<Key = S::Key, Entry = S::Entry>,
{
    reader: ReadHandle<S, B>,
    slot: Arc<Slot<S::Key>>,
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> ReadHandle<S, B>
where
    S::Key: Clone + Eq + Hash,
{
    /// Registers under the read lock. The first update requests a full sync.
    /// Capacity counts distinct keys. Key equality must match the backend.
    ///
    /// ```
    /// use nos_platform::data::{Table, TableSpec, share_table};
    /// use std::num::NonZeroUsize;
    /// struct Ports;
    /// impl TableSpec for Ports {
    ///     type Key = u32;
    ///     type Entry = String;
    ///     const NAME: &'static str = "ports";
    /// }
    /// let (mut writer, reader) = share_table(Table::<Ports>::new());
    /// let mut sub = reader.subscribe(NonZeroUsize::MIN).unwrap();
    /// writer.insert(1, "up".into()).unwrap();
    /// let mut count = 0;
    /// let version = sub.resync(|_, _| count += 1).unwrap();
    /// assert_eq!((count, version), (1, 1));
    /// ```
    pub fn subscribe(&self, capacity: NonZeroUsize) -> Result<Subscription<S, B>, Poisoned> {
        let _state = self.read()?;
        let slot = Arc::new(Slot {
            pending: Mutex::new(None),
            notify: Notify::new(),
            capacity: capacity.get(),
            clone_key: S::Key::clone,
            record: Slot::record,
        });
        self.0
            .subscribers
            .registry
            .lock()
            .map_err(|_| Poisoned)?
            .slots
            .push(Arc::downgrade(&slot));
        Ok(Subscription {
            reader: self.clone(),
            slot,
        })
    }
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> Subscription<S, B> {
    /// Visits a consistent full view and acknowledges it at the returned version.
    /// Replace prior derived state, including deletions. The read lock covers the
    /// entire scan. Do not block or re-enter this table from the callback.
    pub fn resync(&mut self, mut visit: impl FnMut(&S::Key, &S::Entry)) -> Result<u64, Poisoned> {
        let state = self.reader.read()?;
        for (key, value) in state.table.iter() {
            visit(key, value);
        }
        let old = self
            .slot
            .pending
            .lock()
            .map_err(|_| Poisoned)?
            .replace(HashSet::new());
        let version = state.version;
        drop(state);
        drop(old);
        Ok(version)
    }

    fn take(&self) -> Result<Option<SubscriptionUpdate<S::Key>>, Poisoned> {
        let state = self.reader.read()?;
        let closed = self
            .reader
            .0
            .subscribers
            .registry
            .lock()
            .map_err(|_| Poisoned)?
            .closed;
        let mut pending = self.slot.pending.lock().map_err(|_| Poisoned)?;
        Ok(match pending.as_mut() {
            None => Some(SubscriptionUpdate::ResyncRequired),
            Some(keys) if !keys.is_empty() => Some(SubscriptionUpdate::Changes {
                keys: std::mem::take(keys),
                version: state.version,
            }),
            Some(_) if closed => Some(SubscriptionUpdate::Closed),
            Some(_) => None,
        })
    }

    /// Cancellation safe. Only a ready return consumes changes. On poison stop
    /// using this table. ResyncRequired and Closed persist until sync or drop.
    pub async fn next(&mut self) -> Result<SubscriptionUpdate<S::Key>, Poisoned> {
        loop {
            if let Some(update) = self.take()? {
                return Ok(update);
            }
            // A single waiter and notify_one's stored permit cover the gap.
            self.slot.notify.notified().await;
        }
    }
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> Drop for Subscription<S, B> {
    fn drop(&mut self) {
        let mut registry = self
            .reader
            .0
            .subscribers
            .registry
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        registry
            .slots
            .retain(|weak| weak.as_ptr() != Arc::as_ptr(&self.slot));
        if registry.slots.is_empty() {
            registry.slots = Vec::new();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Table, share_table};

    struct Numbers;
    impl TableSpec for Numbers {
        type Key = u32;
        type Entry = u32;
        const NAME: &'static str = "numbers";
    }

    #[test]
    fn dropped_subscribers_release_pending_keys_and_registry_entries() {
        let (mut writer, reader) = share_table(Table::<Numbers>::new());
        for n in 0..128 {
            let mut sub = reader.subscribe(NonZeroUsize::MIN).unwrap();
            let weak = Arc::downgrade(&sub.slot);
            sub.resync(|_, _| {}).unwrap();
            writer.upsert(1, n).unwrap();
            assert_eq!(sub.slot.pending.lock().unwrap().as_ref().unwrap().len(), 1);
            writer.upsert(2, n).unwrap();
            assert!(sub.slot.pending.lock().unwrap().is_none());
            drop(sub);
            assert!(weak.upgrade().is_none());
            assert!(
                reader
                    .0
                    .subscribers
                    .registry
                    .lock()
                    .unwrap()
                    .slots
                    .is_empty()
            );
        }
    }
}
