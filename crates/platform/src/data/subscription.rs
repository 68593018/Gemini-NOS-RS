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

struct Pending<K> {
    // This set covers exactly the changes after this acknowledged version.
    since: u64,
    keys: HashSet<K>,
}

pub(super) enum Changes<'a, K> {
    Shared(&'a [K]),
    Batch(Vec<K>),
    Single(K),
}

struct Slot<K> {
    // None is a sticky resync request. No keys accumulate in this state.
    pending: Mutex<Option<Pending<K>>>,
    notify: Notify,
    capacity: usize,
    // Only subscription construction needs the extra key bounds.
    clone_key: fn(&K) -> K,
    compact: fn(&mut Vec<K>),
    record: fn(&Self, Changes<'_, K>, bool, &mut Option<u64>),
}

impl<K: Clone + Eq + Hash> Slot<K> {
    // A short repeated cycle is common in round-robin updates. Only omit
    // a suffix after proving every element equals its earlier representative.
    fn compact(keys: &mut Vec<K>) {
        let Some(offset) = keys[1..=32].iter().position(|k| k == &keys[0]) else {
            return;
        };
        let period = offset + 1;
        if keys[period..] == keys[..keys.len() - period] {
            keys.truncate(period);
        }
    }

    fn record(&self, changes: Changes<'_, K>, wrapped: bool, fresh_since: &mut Option<u64>) {
        #[cfg(any(test, feature = "bench-metrics"))]
        super::metrics::increment(3);
        let mut pending = self
            .pending
            .lock()
            .expect("pending lock failed during write");
        if wrapped {
            *pending = None;
            return;
        }
        let Some(Pending { since, keys }) = pending.as_mut() else {
            return;
        };
        let result = match changes {
            Changes::Shared(slice) => {
                // All slots end at the same pre-batch version. A later start
                // is a subset. Reuse proof of absence, never a hash or a set.
                let proven = fresh_since.is_some_and(|start| start <= *since);
                self.extend(keys, slice, !proven, K::clone)
            }
            Changes::Batch(owned) => self.extend(keys, owned, false, std::convert::identity),
            Changes::Single(key) => self.extend(keys, [key], false, std::convert::identity),
        };
        match result {
            None => *pending = None,
            Some(true) => {
                *fresh_since = Some(fresh_since.map_or(*since, |start| start.min(*since)))
            }
            Some(false) => {}
        }
    }

    // None means overflow. True means every key was new, including within
    // this batch. A borrowed key is cloned only when needed for insertion.
    fn extend<Q: std::borrow::Borrow<K>>(
        &self,
        keys: &mut HashSet<K>,
        changes: impl IntoIterator<Item = Q>,
        check: bool,
        own: fn(Q) -> K,
    ) -> Option<bool> {
        let mut all_new = true;
        for key in changes {
            let full = keys.len() == self.capacity;
            if (check || full) && keys.contains(key.borrow()) {
                all_new = false;
                continue;
            }
            if full {
                return None;
            }
            #[cfg(feature = "bench-profile")]
            let growth = (keys.len() == keys.capacity())
                .then(|| (keys.capacity(), std::time::Instant::now()));
            let inserted = keys.insert(own(key));
            all_new &= inserted;
            #[cfg(feature = "bench-profile")]
            {
                if let Some((old, start)) = growth
                    && keys.capacity() > old
                {
                    super::metrics::add(7, start.elapsed().as_nanos() as u64);
                    super::metrics::add(6, 1);
                }
                super::metrics::add(5, u64::from(inserted));
            }
        }
        Some(all_new)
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

    pub(super) fn publish(&mut self, mut changes: Changes<'_, K>, wrapped: bool) {
        #[cfg(feature = "bench-profile")]
        let publish = std::time::Instant::now();
        let Some((last, others)) = self.slots.split_last() else {
            return;
        };
        if !wrapped
            && !others.is_empty()
            && let Changes::Batch(keys) = &mut changes
            && keys.len() >= 64
        {
            (last.compact)(keys);
        }
        let slice = match &changes {
            Changes::Shared(s) => *s,
            Changes::Single(k) => std::slice::from_ref(k),
            Changes::Batch(v) => v.as_slice(),
        };
        if slice.is_empty() {
            return;
        }
        let mut fresh_since = None;
        for slot in others {
            (slot.record)(slot, Changes::Shared(slice), wrapped, &mut fresh_since);
        }
        // The last slot can try insertion directly without any extra Clone.
        (last.record)(last, changes, wrapped, &mut fresh_since);
        self.wake = true;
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
            compact: Slot::compact,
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
            .replace(Pending {
                since: state.version,
                keys: HashSet::new(),
            });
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
            Some(Pending { since, keys }) if !keys.is_empty() => {
                *since = state.version;
                Some(SubscriptionUpdate::Changes {
                    keys: std::mem::take(keys),
                    version: state.version,
                })
            }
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

// Erase the existing subscription once. The concrete object still owns its
// original slot and reader and therefore uses exactly the M1 Drop path.
trait Cursor<S: TableSpec>: Send + Sync {
    fn take(&self) -> Result<Option<SubscriptionUpdate<S::Key>>, Poisoned>;
    fn notify(&self) -> &Notify;
    fn resync(&mut self, visit: &mut dyn FnMut(&S::Key, &S::Entry)) -> Result<u64, Poisoned>;
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> Cursor<S> for Subscription<S, B>
where
    Self: Send + Sync,
{
    fn take(&self) -> Result<Option<SubscriptionUpdate<S::Key>>, Poisoned> {
        Subscription::take(self)
    }
    fn notify(&self) -> &Notify {
        &self.slot.notify
    }
    fn resync(&mut self, visit: &mut dyn FnMut(&S::Key, &S::Entry)) -> Result<u64, Poisoned> {
        Subscription::resync(self, visit)
    }
}

/// Backend-independent single-consumer subscription. The only box is created
/// at registration. Dropping a pending next() leaves the pending set intact.
pub struct PublicSubscription<S: TableSpec>(Box<dyn Cursor<S>>);

impl<S: TableSpec> PublicSubscription<S> {
    pub(super) fn new<B: Storage<Key = S::Key, Entry = S::Entry>>(sub: Subscription<S, B>) -> Self
    where
        Subscription<S, B>: Send + Sync + 'static,
    {
        Self(Box::new(sub))
    }

    /// Acknowledge a complete snapshot under the same lock as the scan.
    pub fn resync(&mut self, mut visit: impl FnMut(&S::Key, &S::Entry)) -> Result<u64, Poisoned> {
        self.0.resync(&mut visit)
    }

    /// Only take acknowledges an update. Single-waiter Notify stores a permit
    /// for a concurrent publish between the check and the await.
    pub async fn next(&mut self) -> Result<SubscriptionUpdate<S::Key>, Poisoned> {
        loop {
            if let Some(update) = self.0.take()? {
                return Ok(update);
            }
            self.0.notify().notified().await;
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
            assert_eq!(
                sub.slot
                    .pending
                    .lock()
                    .unwrap()
                    .as_ref()
                    .unwrap()
                    .keys
                    .len(),
                1
            );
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
