//! Synchronous typed tables with statically selected storage.
//!
//! ```
//! use nos_platform::data::{Table, TableSpec};
//! struct Labels;
//! impl TableSpec for Labels {
//!     type Key = u32;
//!     type Entry = String;
//!     const NAME: &'static str = "labels";
//! }
//! let mut labels = Table::<Labels>::new();
//! labels.insert(1, "first".into()).unwrap();
//! assert_eq!(labels.get(&1).map(String::as_str), Some("first"));
//! ```

mod shared;
mod storage;
mod subscription;

pub use shared::{
    Mutation, Outcome, Poisoned, ReadHandle, SharedWriteError, WriteHandle, share_table,
};
use std::collections::HashMap;
use std::marker::PhantomData;
pub use storage::Storage;
pub use subscription::{Subscription, SubscriptionUpdate};

pub use nos_contract::TableSpec;

/// A rejected conditional write returns the unconsumed entry to the caller.
#[derive(Debug, PartialEq, Eq)]
pub enum WriteError<V> {
    /// An insert would overwrite an existing entry.
    AlreadyExists(V),
    /// An update would create a new entry.
    Missing(V),
}

/// A table owns its backend. Reads borrow the table and writes require exclusive access.
///
/// A key must match the specification.
/// ```compile_fail,E0308
/// use nos_platform::data::{Table, TableSpec};
/// struct A;
/// impl TableSpec for A { type Key = u32; type Entry = String; const NAME: &'static str = "a"; }
/// let table = Table::<A>::new();
/// table.get(&1_u64);
/// ```
///
/// Entries are also checked at compile time.
/// ```compile_fail,E0308
/// use nos_platform::data::{Table, TableSpec};
/// struct A;
/// impl TableSpec for A { type Key = u32; type Entry = String; const NAME: &'static str = "a"; }
/// let mut table = Table::<A>::new();
/// let _ = table.insert(1, 42_u32);
/// ```
///
/// A mismatched backend cannot be attached.
/// ```compile_fail,E0271
/// use nos_platform::data::{Table, TableSpec};
/// use std::collections::HashMap;
/// struct A;
/// impl TableSpec for A { type Key = u32; type Entry = String; const NAME: &'static str = "a"; }
/// let _ = Table::<A, _>::with_storage(HashMap::<u32, bool>::new());
/// ```
///
/// Distinct specifications keep tables distinct even when their fields match.
/// ```compile_fail,E0308
/// use nos_platform::data::{Table, TableSpec};
/// struct A;
/// struct B;
/// impl TableSpec for A { type Key = u32; type Entry = String; const NAME: &'static str = "a"; }
/// impl TableSpec for B { type Key = u32; type Entry = String; const NAME: &'static str = "b"; }
/// let _: Table<A> = Table::<B>::new();
/// ```
///
/// A live read cannot overlap a write.
/// ```compile_fail,E0502
/// use nos_platform::data::{Table, TableSpec};
/// struct A;
/// impl TableSpec for A { type Key = u32; type Entry = String; const NAME: &'static str = "a"; }
/// let mut table = Table::<A>::new();
/// let borrowed = table.get(&1);
/// table.remove(&1);
/// assert!(borrowed.is_none());
/// ```
pub struct Table<S: TableSpec, B = HashMap<<S as TableSpec>::Key, <S as TableSpec>::Entry>>
where
    B: Storage<Key = S::Key, Entry = S::Entry>,
{
    storage: B,
    spec: PhantomData<fn() -> S>,
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry>> Table<S, B> {
    /// Takes ownership of a backend, retaining any existing entries.
    pub fn with_storage(storage: B) -> Self {
        Self {
            storage,
            spec: PhantomData,
        }
    }

    /// Borrows an entry without cloning it.
    pub fn get(&self, key: &S::Key) -> Option<&S::Entry> {
        self.storage.get(key)
    }

    /// Checks key membership.
    pub fn contains(&self, key: &S::Key) -> bool {
        self.storage.contains(key)
    }

    /// Adds a new pair. On duplicate key the stored value is unchanged.
    pub fn insert(&mut self, key: S::Key, entry: S::Entry) -> Result<(), WriteError<S::Entry>> {
        if self.contains(&key) {
            return Err(WriteError::AlreadyExists(entry));
        }
        self.storage.insert(key, entry);
        Ok(())
    }

    /// Replaces an existing entry, dropping the old value. Missing keys stay absent.
    pub fn update(&mut self, key: S::Key, entry: S::Entry) -> Result<(), WriteError<S::Entry>> {
        if !self.contains(&key) {
            return Err(WriteError::Missing(entry));
        }
        self.storage.insert(key, entry);
        Ok(())
    }

    /// Inserts or replaces, returning the old entry only on replacement.
    pub fn upsert(&mut self, key: S::Key, entry: S::Entry) -> Option<S::Entry> {
        self.storage.insert(key, entry)
    }

    /// Returns the removed entry or None for an absent key.
    pub fn remove(&mut self, key: &S::Key) -> Option<S::Entry> {
        self.storage.remove(key)
    }

    /// Number of stored pairs.
    pub fn len(&self) -> usize {
        self.storage.len()
    }

    /// Whether there are no entries.
    pub fn is_empty(&self) -> bool {
        self.storage.is_empty()
    }

    /// Visits every pair by reference in unspecified order.
    pub fn iter(&self) -> impl Iterator<Item = (&S::Key, &S::Entry)> {
        self.storage.iter()
    }
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry> + Default> Table<S, B> {
    /// Creates a table with the backend's default contents.
    pub fn new() -> Self {
        Self::with_storage(B::default())
    }
}

impl<S: TableSpec, B: Storage<Key = S::Key, Entry = S::Entry> + Default> Default for Table<S, B> {
    fn default() -> Self {
        Self::new()
    }
}

/// Per-thread diagnostics for the release benchmark and lock-count tests.
#[cfg(any(test, feature = "bench-metrics"))]
#[doc(hidden)]
pub mod metrics {
    use std::cell::Cell;
    thread_local! {
        static COUNTS: Cell<[u64; 5]> = const { Cell::new([0; 5]) };
    }
    pub(super) fn increment(index: usize) {
        COUNTS.with(|counts| {
            let mut values = counts.get();
            values[index] += 1;
            counts.set(values);
        });
    }
    /// Reset and return reads, writes, registry snapshots, slot records and notify calls.
    pub fn take() -> [u64; 5] {
        COUNTS.take()
    }

    #[cfg(feature = "bench-profile")]
    thread_local! {
        static PROFILE: Cell<[u64; 9]> = const { Cell::new([0; 9]) };
    }

    #[cfg(feature = "bench-profile")]
    pub(super) fn add(index: usize, delta: u64) {
        PROFILE.with(|counts| {
            let mut values = counts.get();
            values[index] += delta;
            counts.set(values);
        });
    }

    /// Wait, held, registry, publish and notify ns, inserts, growths,
    /// growth insert ns and temporary changes-vector capacity increases.
    #[cfg(feature = "bench-profile")]
    pub fn profile() -> [u64; 9] {
        PROFILE.take()
    }
}

mod directory;
mod reader;
pub use directory::{Capability, DirectoryError, Prepared, Request, Tables};
pub use reader::{OrderedReader, Page, PrefixReader, Reader};
pub use storage::{Bounds, OrderedStorage, PrefixStorage};
pub use subscription::PublicSubscription;

mod patricia;
pub use patricia::PatriciaTrie;
