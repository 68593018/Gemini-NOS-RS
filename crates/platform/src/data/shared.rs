use super::{Storage, Table, TableSpec, WriteError};
use std::collections::HashMap;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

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
    let shared = Arc::new(RwLock::new(table));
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
    Arc<RwLock<Table<S, B>>>,
)
where
    B: Storage<Key = S::Key, Entry = S::Entry>;

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> Clone for ReadHandle<S, B> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> ReadHandle<S, B> {
    fn read(&self) -> Result<RwLockReadGuard<'_, Table<S, B>>, Poisoned> {
        self.0.read().map_err(|_| Poisoned)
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
        let table = self.read()?;
        Ok(f(table.get(key)))
    }

    /// Checks membership under a read lock.
    pub fn contains(&self, key: &S::Key) -> Result<bool, Poisoned> {
        Ok(self.read()?.contains(key))
    }

    /// Returns the number of entries at the time of this read.
    pub fn len(&self) -> Result<usize, Poisoned> {
        Ok(self.read()?.len())
    }

    /// Checks whether the table is empty at the time of this read.
    pub fn is_empty(&self) -> Result<bool, Poisoned> {
        Ok(self.read()?.is_empty())
    }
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
    Arc<RwLock<Table<S, B>>>,
)
where
    B: Storage<Key = S::Key, Entry = S::Entry>;

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> WriteHandle<S, B> {
    fn write(&mut self) -> Result<RwLockWriteGuard<'_, Table<S, B>>, Poisoned> {
        self.0.write().map_err(|_| Poisoned)
    }

    /// Inserts only when absent. The check and write share one exclusive lock.
    pub fn insert(
        &mut self,
        key: S::Key,
        entry: S::Entry,
    ) -> Result<(), SharedWriteError<S::Entry>> {
        self.write()
            .map_err(|_| SharedWriteError::Poisoned)?
            .insert(key, entry)
            .map_err(SharedWriteError::Rejected)
    }

    /// Replaces only when present. The old entry is dropped under the lock.
    pub fn update(
        &mut self,
        key: S::Key,
        entry: S::Entry,
    ) -> Result<(), SharedWriteError<S::Entry>> {
        self.write()
            .map_err(|_| SharedWriteError::Poisoned)?
            .update(key, entry)
            .map_err(SharedWriteError::Rejected)
    }

    /// Inserts or replaces, returning the old entry if present.
    pub fn upsert(&mut self, key: S::Key, entry: S::Entry) -> Result<Option<S::Entry>, Poisoned> {
        Ok(self.write()?.upsert(key, entry))
    }

    /// Removes and returns the entry, or None if absent.
    pub fn remove(&mut self, key: &S::Key) -> Result<Option<S::Entry>, Poisoned> {
        Ok(self.write()?.remove(key))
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
                    let blocked = matches!(reader.0.try_read(), Err(TryLockError::WouldBlock));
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
    }
}
