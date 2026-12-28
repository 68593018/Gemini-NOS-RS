use std::collections::HashMap;
use std::hash::Hash;

/// An exclusively owned collection of unique keys with exact lookups.
///
/// Membership must stay stable between writes. Insertion must accept every
/// valid pair. Iteration visits each pair once, in unspecified order.
pub trait Storage {
    /// Key used for lookup and insertion.
    type Key;
    /// Value held by the backend.
    type Entry;

    /// Borrows the current value, if present.
    fn get(&self, key: &Self::Key) -> Option<&Self::Entry>;

    /// Uses the same key equivalence as insertion and removal.
    fn contains(&self, key: &Self::Key) -> bool {
        self.get(key).is_some()
    }

    /// Inserts or replaces a value, returning the previous value if present.
    fn insert(&mut self, key: Self::Key, value: Self::Entry) -> Option<Self::Entry>;

    /// Removes and returns the value, leaving missing keys untouched.
    fn remove(&mut self, key: &Self::Key) -> Option<Self::Entry>;

    /// Number of distinct keys.
    fn len(&self) -> usize;

    /// Whether the collection has no entries.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Borrows all stored pairs without exposing mutable access.
    fn iter(&self) -> impl Iterator<Item = (&Self::Key, &Self::Entry)>;
}

impl<K: Eq + Hash, V> Storage for HashMap<K, V> {
    type Key = K;
    type Entry = V;

    fn get(&self, key: &K) -> Option<&V> {
        HashMap::get(self, key)
    }

    fn insert(&mut self, key: K, value: V) -> Option<V> {
        HashMap::insert(self, key, value)
    }

    fn remove(&mut self, key: &K) -> Option<V> {
        HashMap::remove(self, key)
    }

    fn len(&self) -> usize {
        HashMap::len(self)
    }

    fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        HashMap::iter(self)
    }
}
