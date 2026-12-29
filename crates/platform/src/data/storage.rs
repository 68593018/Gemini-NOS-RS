use std::collections::{BTreeMap, HashMap};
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

/// Borrowed lower and upper query endpoints.
pub type Bounds<'a, K> = (std::ops::Bound<&'a K>, std::ops::Bound<&'a K>);

/// Ascending unique keys. Locate the lower bound using an index, even if the
/// boundary key has been removed. Never sort or scan the whole table to seek.
/// Readers filter empty/reversed intervals before calling range.
pub trait OrderedStorage: Storage<Key: Ord> {
    fn range<'a>(
        &'a self,
        bounds: Bounds<'_, Self::Key>,
    ) -> impl Iterator<Item = (&'a Self::Key, &'a Self::Entry)> + 'a;

    fn seek(&self, key: &Self::Key) -> Option<(&Self::Key, &Self::Entry)> {
        use std::ops::Bound::*;
        self.range((Included(key), Unbounded)).next()
    }

    fn next(&self, key: &Self::Key) -> Option<(&Self::Key, &Self::Entry)> {
        use std::ops::Bound::*;
        self.range((Excluded(key), Unbounded)).next()
    }
}

/// Independent prefix index. Exact match is Storage::get. Inputs must be
/// canonical. An absent match returns None or an empty iterator.
/// No ordering capability or fallback to Storage::iter is implied.
pub trait PrefixStorage: Storage<Key: nos_contract::PrefixKey> {
    /// Most specific covering prefix, including the query itself.
    fn longest_match(&self, key: &Self::Key) -> Option<(&Self::Key, &Self::Entry)>;
    /// Strict covering prefixes, nearest first.
    fn ancestors<'a>(
        &'a self,
        key: &'a Self::Key,
    ) -> impl Iterator<Item = (&'a Self::Key, &'a Self::Entry)>;
    /// Strict subprefixes, in backend order.
    fn descendants<'a>(
        &'a self,
        key: &'a Self::Key,
    ) -> impl Iterator<Item = (&'a Self::Key, &'a Self::Entry)>;
    fn parent<'a>(&'a self, key: &'a Self::Key) -> Option<(&'a Self::Key, &'a Self::Entry)> {
        self.ancestors(key).next()
    }
}

impl<K: Ord, V> Storage for BTreeMap<K, V> {
    type Key = K;
    type Entry = V;

    fn get(&self, key: &K) -> Option<&V> {
        BTreeMap::get(self, key)
    }

    fn insert(&mut self, key: K, value: V) -> Option<V> {
        BTreeMap::insert(self, key, value)
    }

    fn remove(&mut self, key: &K) -> Option<V> {
        BTreeMap::remove(self, key)
    }

    fn len(&self) -> usize {
        BTreeMap::len(self)
    }

    fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        BTreeMap::iter(self)
    }
}

impl<K: Ord, V> OrderedStorage for BTreeMap<K, V> {
    fn range<'a>(&'a self, bounds: Bounds<'_, K>) -> impl Iterator<Item = (&'a K, &'a V)> + 'a {
        use std::ops::Bound::*;
        // Direct trait calls bypass OrderedReader's empty-interval check.
        match bounds {
            (Excluded(a), Excluded(b)) if a == b => Default::default(),
            (Included(a) | Excluded(a), Included(b) | Excluded(b)) if a > b => Default::default(),
            _ => self.range::<K, _>(bounds),
        }
    }
}
