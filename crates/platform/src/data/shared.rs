use super::subscription::{Changes, Subscribers};
use super::{Storage, Table, TableSpec, WriteError};
use std::collections::HashMap;
use std::sync::{Arc, RwLock, RwLockReadGuard};

pub(super) struct Shared<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> {
    data: RwLock<Versioned<S, B>>,
    pub(super) subscribers: Subscribers<S::Key>,
}

pub(super) struct Versioned<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> {
    pub(super) table: Table<S, B>,
    pub(super) version: u64,
}

/// An exclusive operation panicked. Further access to this table is refused.
#[derive(Debug, PartialEq, Eq)]
pub struct Poisoned;

/// Conditional writes can fail before locking or be rejected by the table.
#[derive(Debug, PartialEq, Eq)]
pub enum SharedWriteError<V> {
    /// The lock was poisoned. The supplied key and value are dropped.
    Poisoned,
    /// The table rejected the operation and returns the submitted value.
    Rejected(WriteError<V>),
}

/// Moves an existing table into shared ownership without copying its entries.
/// The writer is issued once. Readers keep the data alive after it is dropped.
///
/// ```
/// use nos_platform::data::{Table, TableSpec, share_table};
/// struct Labels;
/// impl TableSpec for Labels { type Key = u32; type Entry = String; const NAME: &'static str = "labels"; }
/// let (mut writer, reader) = share_table(Table::<Labels>::new());
/// writer.insert(1, "port".into()).unwrap();
/// drop(writer);
/// assert_eq!(reader.with_entry(&1, |v| v.map(String::len)), Ok(Some(4)));
/// ```
pub fn share_table<S, B>(table: Table<S, B>) -> (WriteHandle<S, B>, ReadHandle<S, B>)
where
    S: TableSpec,
    B: Storage<Key = S::Key, Entry = S::Entry>,
{
    let shared = Arc::new(Shared {
        data: RwLock::new(Versioned { table, version: 0 }),
        subscribers: Subscribers::new(),
    });
    (WriteHandle(Arc::clone(&shared)), ReadHandle(shared))
}

/// A cloneable read capability. No guard or mutable table is exposed.
///
/// ```compile_fail,E0599
/// use nos_platform::data::{ReadHandle, TableSpec};
/// fn write<S: TableSpec<Key = u32, Entry = u32>>(mut r: ReadHandle<S>) {
///     let _ = r.insert(1, 2);
/// }
/// ```
///
/// ```compile_fail,E0277
/// use nos_platform::data::{ReadHandle, WriteHandle, TableSpec};
/// fn elevate<S: TableSpec<Key = u32, Entry = u32>>(r: ReadHandle<S>) -> WriteHandle<S> {
///     r.into()
/// }
/// ```
///
/// ```compile_fail,E0308
/// use nos_platform::data::{ReadHandle, TableSpec};
/// fn mix<A, B>(r: ReadHandle<A>) -> ReadHandle<B>
/// where A: TableSpec<Key = u32, Entry = u32>, B: TableSpec<Key = u32, Entry = u32> {
///     r
/// }
/// ```
pub struct ReadHandle<S: TableSpec, B = HashMap<<S as TableSpec>::Key, <S as TableSpec>::Entry>>(
    pub(super) Arc<Shared<S, B>>,
)
where
    B: Storage<Key = S::Key, Entry = S::Entry>;

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> Clone for ReadHandle<S, B> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> ReadHandle<S, B> {
    pub(super) fn read(&self) -> Result<RwLockReadGuard<'_, Versioned<S, B>>, Poisoned> {
        #[cfg(any(test, feature = "bench-metrics"))]
        super::metrics::increment(0);
        self.0.data.read().map_err(|_| Poisoned)
    }

    /// Table-local count of committed changes, initially zero.
    pub fn version(&self) -> Result<u64, Poisoned> {
        Ok(self.read()?.version)
    }

    /// Runs a short callback while holding the read lock, also for a missing key.
    /// Do not block, await, or re-enter this table. Return an independent result.
    ///
    /// ```compile_fail
    /// use nos_platform::data::{ReadHandle, TableSpec};
    /// fn escape<S: TableSpec<Key = u32, Entry = String>>(r: &ReadHandle<S>) -> &String {
    ///     r.with_entry(&1, |v| v.unwrap()).unwrap()
    /// }
    /// ```
    pub fn with_entry<R>(
        &self,
        key: &S::Key,
        f: impl FnOnce(Option<&S::Entry>) -> R,
    ) -> Result<R, Poisoned> {
        let state = self.read()?;
        Ok(f(state.table.get(key)))
    }

    /// Visits keys in input order, including repeats and misses (None).
    /// Returns the matching version. Keep callbacks short and nonblocking,
    /// without re-entering this table. One read lock spans all visits.
    ///
    /// ```compile_fail
    /// use nos_platform::data::{ReadHandle, TableSpec};
    /// fn escape<S: TableSpec<Key=u32, Entry=String>>(r: &ReadHandle<S>) -> &String {
    ///     let mut found = None;
    ///     r.with_entries(&[1], |_, v| found = v).unwrap();
    ///     found.unwrap()
    /// }
    /// ```
    pub fn with_entries(
        &self,
        keys: &[S::Key],
        mut visit: impl FnMut(&S::Key, Option<&S::Entry>),
    ) -> Result<u64, Poisoned> {
        let state = self.read()?;
        for key in keys {
            visit(key, state.table.get(key));
        }
        Ok(state.version)
    }

    /// Visits all pairs in storage order and returns the matching version.
    /// The entire scan blocks writers. Do not block, await or re-enter.
    pub fn with_all(&self, mut visit: impl FnMut(&S::Key, &S::Entry)) -> Result<u64, Poisoned> {
        let state = self.read()?;
        for (key, value) in state.table.iter() {
            visit(key, value);
        }
        Ok(state.version)
    }

    /// Checks membership under a read lock.
    pub fn contains(&self, key: &S::Key) -> Result<bool, Poisoned> {
        Ok(self.read()?.table.contains(key))
    }

    /// Returns the number of entries at the time of this read.
    pub fn len(&self) -> Result<usize, Poisoned> {
        Ok(self.read()?.table.len())
    }

    /// Checks whether the table is empty at the time of this read.
    pub fn is_empty(&self) -> Result<bool, Poisoned> {
        Ok(self.read()?.table.is_empty())
    }
}

/// Owned operations executed in input order under one table write lock.
#[derive(Debug)]
pub enum Mutation<K, V> {
    Insert(K, V),
    Update(K, V),
    Upsert(K, V),
    Remove(K),
}

/// One result per operation, preserving rejected values and returned old values.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome<V> {
    Inserted,
    Updated,
    Upserted(Option<V>),
    Removed(V),
    MissingRemove,
    Rejected(WriteError<V>),
}

/// The sole write capability. Send and Sync follow the underlying shared table.
/// Even when Sync, writing requires an exclusive borrow of this handle.
///
/// ```compile_fail,E0599
/// use nos_platform::data::{WriteHandle, TableSpec};
/// fn duplicate<S: TableSpec<Key = u32, Entry = u32>>(w: WriteHandle<S>) {
///     let _ = w.clone();
/// }
/// ```
///
/// ```compile_fail,E0382
/// use nos_platform::data::{WriteHandle, TableSpec};
/// fn transfer<S: TableSpec<Key = u32, Entry = u32>>(mut w: WriteHandle<S>) {
///     let _new_owner = w;
///     let _ = w.remove(&1);
/// }
/// ```
pub struct WriteHandle<S: TableSpec, B = HashMap<<S as TableSpec>::Key, <S as TableSpec>::Entry>>(
    Arc<Shared<S, B>>,
)
where
    B: Storage<Key = S::Key, Entry = S::Entry>;

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> WriteHandle<S, B> {
    // Drop the guard before Batch wakes waiters, including during unwind.
    fn commit<R>(
        &mut self,
        apply: impl FnOnce(&mut Versioned<S, B>, &mut super::subscription::Batch<S::Key>) -> R,
    ) -> Result<R, Poisoned> {
        let mut batch;
        #[cfg(any(test, feature = "bench-metrics"))]
        super::metrics::increment(1);
        #[cfg(feature = "bench-profile")]
        let wait = std::time::Instant::now();
        let mut state = self.0.data.write().map_err(|_| Poisoned)?;
        #[cfg(feature = "bench-profile")]
        let held = std::time::Instant::now();
        #[cfg(feature = "bench-profile")]
        super::metrics::add(0, wait.elapsed().as_nanos() as u64);
        #[cfg(feature = "bench-profile")]
        let registry = std::time::Instant::now();
        batch = self.0.subscribers.batch()?;
        #[cfg(feature = "bench-profile")]
        super::metrics::add(2, registry.elapsed().as_nanos() as u64);
        let result = apply(&mut state, &mut batch);
        #[cfg(feature = "bench-profile")]
        super::metrics::add(1, held.elapsed().as_nanos() as u64);
        Ok(result)
    }

    fn modify<Q: std::borrow::Borrow<S::Key>, R>(
        &mut self,
        key: Q,
        apply: impl FnOnce(&mut Table<S, B>, Q) -> (R, bool),
    ) -> Result<R, Poisoned> {
        self.commit(|state, batch| {
            let saved = batch.save_key(key.borrow());
            let (result, changed) = apply(&mut state.table, key);
            if changed {
                state.version = state.version.wrapping_add(1);
                if let Some(key) = saved {
                    batch.publish(Changes::Single(key), state.version == 0);
                }
            }
            result
        })
    }

    /// Applies all operations in order. Rejections do not roll back prior
    /// changes. Poison discards input. Panic unwinds and drops remaining items.
    pub fn apply_batch(
        &mut self,
        operations: Vec<Mutation<S::Key, S::Entry>>,
    ) -> Result<Vec<Outcome<S::Entry>>, Poisoned> {
        use Mutation::*;
        use Outcome::*;
        let mut results = Vec::with_capacity(operations.len());
        self.commit(move |state, batch| {
            let mut changes = Vec::new();
            let mut wrapped = false;
            for op in operations {
                let key = match &op {
                    Insert(k, _) | Update(k, _) | Upsert(k, _) | Remove(k) => k,
                };
                let saved = batch.save_key(key);
                let table = &mut state.table;
                let outcome = match op {
                    Insert(k, v) => table.insert(k, v).map_or_else(Rejected, |_| Inserted),
                    Update(k, v) => table.update(k, v).map_or_else(Rejected, |_| Updated),
                    Upsert(k, v) => Upserted(table.upsert(k, v)),
                    Remove(k) => table.remove(&k).map_or(MissingRemove, Removed),
                };
                if !matches!(outcome, Rejected(_) | MissingRemove) {
                    state.version = state.version.wrapping_add(1);
                    wrapped |= state.version == 0;
                    #[cfg(feature = "bench-profile")]
                    let old_capacity = changes.capacity();
                    changes.extend(saved);
                    #[cfg(feature = "bench-profile")]
                    if old_capacity != changes.capacity() {
                        super::metrics::add(8, 1);
                    }
                }
                results.push(outcome);
            }
            batch.publish(Changes::Batch(changes), wrapped);
            results
        })
    }

    /// Returns true on insertion or replacement. Equality runs under the write
    /// lock and must not block or re-enter. A panic poisons the table.
    pub fn upsert_if_changed(&mut self, key: S::Key, entry: S::Entry) -> Result<bool, Poisoned>
    where
        S::Entry: PartialEq,
    {
        self.modify(key, |table, key| {
            if table.get(&key) == Some(&entry) {
                return (false, false);
            }
            table.upsert(key, entry);
            (true, true)
        })
    }

    /// Inserts only when absent. The check and write share one exclusive lock.
    pub fn insert(
        &mut self,
        key: S::Key,
        entry: S::Entry,
    ) -> Result<(), SharedWriteError<S::Entry>> {
        self.modify(key, |table, key| {
            let result = table.insert(key, entry);
            let changed = result.is_ok();
            (result, changed)
        })
        .map_err(|_| SharedWriteError::Poisoned)?
        .map_err(SharedWriteError::Rejected)
    }

    /// Replaces only when present. The old entry is dropped under the lock.
    pub fn update(
        &mut self,
        key: S::Key,
        entry: S::Entry,
    ) -> Result<(), SharedWriteError<S::Entry>> {
        self.modify(key, |table, key| {
            let result = table.update(key, entry);
            let changed = result.is_ok();
            (result, changed)
        })
        .map_err(|_| SharedWriteError::Poisoned)?
        .map_err(SharedWriteError::Rejected)
    }

    /// Inserts or replaces, returning the old entry if present.
    pub fn upsert(&mut self, key: S::Key, entry: S::Entry) -> Result<Option<S::Entry>, Poisoned> {
        self.modify(key, |table, key| (table.upsert(key, entry), true))
    }

    /// Removes and returns the entry, or None if absent.
    pub fn remove(&mut self, key: &S::Key) -> Result<Option<S::Entry>, Poisoned> {
        self.modify(key, |table, key| {
            let removed = table.remove(key);
            let changed = removed.is_some();
            (removed, changed)
        })
    }
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> Drop for WriteHandle<S, B> {
    fn drop(&mut self) {
        self.0.subscribers.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Barrier, TryLockError};
    use std::thread;

    // One possible key, no Hash or Eq. Pause inside each storage operation
    // so a second thread can probe the lock without exposing it publicly.
    struct Slot;
    struct Key;
    impl TableSpec for Slot {
        type Key = Key;
        type Entry = u32;
        const NAME: &'static str = "slot";
    }

    struct Probe<'a> {
        step: &'a Barrier,
        value: Option<(Key, u32)>,
    }

    impl Probe<'_> {
        fn checkpoint(&self) {
            self.step.wait();
            self.step.wait();
        }
    }

    impl Storage for Probe<'_> {
        type Key = Key;
        type Entry = u32;

        fn get(&self, _: &Key) -> Option<&u32> {
            self.checkpoint();
            self.value.as_ref().map(|(_, v)| v)
        }

        fn insert(&mut self, key: Key, value: u32) -> Option<u32> {
            self.checkpoint();
            self.value.replace((key, value)).map(|(_, v)| v)
        }

        fn remove(&mut self, _: &Key) -> Option<u32> {
            self.value.take().map(|(_, v)| v)
        }

        fn len(&self) -> usize {
            usize::from(self.value.is_some())
        }

        fn iter(&self) -> impl Iterator<Item = (&Key, &u32)> {
            self.value.iter().map(|(k, v)| (k, v))
        }
    }

    #[test]
    fn conditional_writes_exclude_readers_during_check_and_change() {
        let step = Barrier::new(2);
        let table = Table::<Slot, _>::with_storage(Probe {
            step: &step,
            value: None,
        });
        let (mut writer, reader) = share_table(table);
        thread::scope(|scope| {
            let observer = scope.spawn(|| {
                // insert and update each perform one lookup and one mutation.
                std::array::from_fn::<_, 4, _>(|_| {
                    step.wait();
                    let blocked = matches!(reader.0.data.try_read(), Err(TryLockError::WouldBlock));
                    step.wait();
                    blocked
                })
            });
            writer.insert(Key, 1).unwrap();
            writer.update(Key, 2).unwrap();
            assert_eq!(observer.join().unwrap(), [true; 4]);
        });
        assert_eq!(reader.len(), Ok(1));
        assert_eq!(writer.remove(&Key), Ok(Some(2)));
        thread::scope(|scope| {
            let observer = scope.spawn(|| {
                for _ in 0..2 {
                    step.wait();
                    assert!(matches!(
                        reader.0.data.try_read(),
                        Err(TryLockError::WouldBlock)
                    ));
                    step.wait();
                }
            });
            let result = writer
                .apply_batch(vec![Mutation::Upsert(Key, 3), Mutation::Upsert(Key, 4)])
                .unwrap();
            assert_eq!(
                result,
                [Outcome::Upserted(None), Outcome::Upserted(Some(3))]
            );
            observer.join().unwrap();
        });
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;
    use crate::data::SubscriptionUpdate;
    use std::num::NonZeroUsize;

    struct Numbers;
    impl TableSpec for Numbers {
        type Key = u32;
        type Entry = u32;
        const NAME: &'static str = "numbers";
    }

    #[test]
    fn version_wrap_requires_full_sync() {
        let (mut w, r) = share_table(Table::<Numbers>::new());
        r.0.data.write().unwrap().version = u64::MAX;
        let mut sub = r.subscribe(NonZeroUsize::MIN).unwrap();
        assert_eq!(sub.resync(|_, _| {}), Ok(u64::MAX));
        w.insert(1, 2).unwrap();
        assert_eq!(r.version(), Ok(0));
        let mut next = std::pin::pin!(sub.next());
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(matches!(
            next.as_mut().poll(&mut cx),
            std::task::Poll::Ready(Ok(SubscriptionUpdate::ResyncRequired))
        ));
    }
}

#[cfg(test)]
mod batch_tests {
    use super::*;
    use crate::data::{SubscriptionUpdate, metrics};
    use std::num::NonZeroUsize;
    use std::task::{Context, Poll, Waker};

    struct Numbers;
    impl TableSpec for Numbers {
        type Key = u32;
        type Entry = u32;
        const NAME: &'static str = "numbers";
    }

    #[test]
    fn locks_registration_notifications_and_mid_batch_wrap() {
        let (mut w, r) = share_table(Table::<Numbers>::new());
        r.0.data.write().unwrap().version = u64::MAX - 1;
        let mut subs = [(); 2].map(|_| {
            let mut sub = r.subscribe(NonZeroUsize::new(8).unwrap()).unwrap();
            sub.resync(|_, _| {}).unwrap();
            sub
        });
        metrics::take();
        w.apply_batch((0..3).map(|k| Mutation::Insert(k, k)).collect())
            .unwrap();
        assert_eq!(metrics::take(), [0, 1, 1, 2, 2]);
        assert_eq!(r.with_entries(&[1, 2, 1], |_, _| {}), Ok(1));
        assert_eq!(metrics::take(), [1, 0, 0, 0, 0]);
        assert_eq!(r.with_all(|_, _| {}), Ok(1));
        assert_eq!(metrics::take(), [1, 0, 0, 0, 0]);
        for sub in &mut subs {
            let mut cx = Context::from_waker(Waker::noop());
            assert!(matches!(
                std::pin::pin!(sub.next()).poll(&mut cx),
                Poll::Ready(Ok(SubscriptionUpdate::ResyncRequired))
            ));
            sub.resync(|_, _| {}).unwrap();
        }
        metrics::take();
        w.apply_batch(vec![Mutation::Insert(0, 9), Mutation::Remove(9)])
            .unwrap();
        w.apply_batch(vec![]).unwrap();
        assert_eq!(w.upsert_if_changed(1, 1), Ok(false));
        assert_eq!(metrics::take(), [0, 3, 3, 0, 0]);
        assert_eq!(w.upsert_if_changed(1, 9), Ok(true));
        assert_eq!(metrics::take(), [0, 1, 1, 2, 2]);
        assert_eq!(r.version(), Ok(2));
    }
}

#[cfg(test)]
mod public_wrap {
    use super::*;
    use crate::data::{Reader, SubscriptionUpdate};
    use std::{
        num::NonZeroUsize,
        task::{Context, Poll, Waker},
    };

    struct Rows;
    impl TableSpec for Rows {
        type Key = u32;
        type Entry = u32;
        const NAME: &'static str = "wrap";
    }

    #[test]
    fn erased_subscribers_recover_after_single_and_mid_batch_wrap() {
        check_wrap::<HashMap<u32, u32>>();
    }

    #[test]
    fn btree_single_and_mid_batch_wrap() {
        check_wrap::<std::collections::BTreeMap<u32, u32>>();
    }

    fn check_wrap<B: Storage<Key = u32, Entry = u32> + Default + Send + Sync + 'static>() {
        for n in [1, 3] {
            let (mut w, r) = share_table(Table::<Rows, B>::new());
            r.0.data.write().unwrap().version = u64::MAX - 1;
            let public = Reader::new(Arc::new(r));
            let mut subs =
                [(); 2].map(|_| public.subscribe(NonZeroUsize::new(8).unwrap()).unwrap());
            for s in &mut subs {
                s.resync(|_, _| {}).unwrap();
            }
            if n == 1 {
                w.upsert(0, 0).unwrap();
                w.upsert(1, 1).unwrap();
            } else {
                w.apply_batch((0..3).map(|k| Mutation::Upsert(k, k)).collect())
                    .unwrap();
            }
            for s in &mut subs {
                let mut cx = Context::from_waker(Waker::noop());
                assert!(matches!(
                    std::pin::pin!(s.next()).poll(&mut cx),
                    Poll::Ready(Ok(SubscriptionUpdate::ResyncRequired))
                ));
                assert_eq!(
                    s.resync(|k, v| assert_eq!(k, v)),
                    Ok(if n == 1 { 0 } else { 1 })
                );
            }
        }
    }
}

#[cfg(test)]
pub(super) fn near_wrap<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>>(
    r: &ReadHandle<S, B>,
) {
    r.0.data.write().unwrap().version = u64::MAX - 1;
}

#[cfg(test)]
#[path = "../../../../tools/t22/faults.rs"]
mod faults;
