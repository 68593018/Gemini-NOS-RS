//! Compressed binary radix tree. Only the first depth bits of a branch's
//! representative key are meaningful, even after its source entry is removed.
use super::{Bounds, OrderedStorage, PrefixStorage, Storage};
use nos_contract::PrefixKey;
use std::ops::Bound::{self, *};

type Link<K, V> = Option<Box<Node<K, V>>>;
struct Node<K, V> {
    key: K,
    depth: u16,
    value: Option<V>,
    child: [Link<K, V>; 2],
}

/// Single-family prefix index. Keys must obey PrefixKey, with equality by
/// address and length. For OrderedStorage, Ord MUST compare canonical addresses
/// MSB first, then shorter lengths first. Length-first order is incompatible.
/// Inserting a noncanonical key is a programming error and panics before mutation.
pub struct PatriciaTrie<K, V> {
    root: Link<K, V>,
    len: usize,
}
impl<K, V> Default for PatriciaTrie<K, V> {
    fn default() -> Self {
        Self { root: None, len: 0 }
    }
}

fn side<K: PrefixKey>(key: &K, i: u16) -> usize {
    key.bit_at(i).expect("missing prefix bit") as usize
}

impl<K: PrefixKey, V> Node<K, V> {
    fn leaf(key: K, value: V) -> Box<Self> {
        Box::new(Self {
            depth: key.prefix_len(),
            key,
            value: Some(value),
            child: [None, None],
        })
    }
    // The parent already checked all bits before start.
    fn common(&self, key: &K, start: u16) -> u16 {
        #[cfg(test)]
        count_visit();
        let end = self.depth.min(key.prefix_len());
        (start..end)
            .find(|&i| side(&self.key, i) != side(key, i))
            .unwrap_or(end)
    }
    fn pair(&self) -> Option<(&K, &V)> {
        self.value.as_ref().map(|v| (&self.key, v))
    }
    fn put(slot: &mut Link<K, V>, key: K, value: V, start: u16) -> Option<V>
    where
        K: Clone,
    {
        let Some(node) = slot else {
            *slot = Some(Self::leaf(key, value));
            return None;
        };
        let d = node.common(&key, start);
        if d == node.depth {
            if d == key.prefix_len() {
                node.key = key;
                return node.value.replace(value);
            }
            return Self::put(&mut node.child[side(&key, d)], key, value, d + 1);
        }
        let old = side(&node.key, d);
        let mut parent = if d == key.prefix_len() {
            Self::leaf(key, value)
        } else {
            let mut branch = Box::new(Self {
                key: key.clone(),
                depth: d,
                value: None,
                child: [None, None],
            });
            branch.child[1 - old] = Some(Self::leaf(key, value));
            branch
        };
        parent.child[old] = slot.take();
        *slot = Some(parent);
        None
    }
    fn delete(slot: &mut Link<K, V>, key: &K, start: u16) -> Option<V> {
        let node = slot.as_mut()?;
        let d = node.depth;
        if node.common(key, start) != d {
            return None;
        }
        let removed = if d == key.prefix_len() {
            node.value.take()?
        } else {
            Self::delete(&mut node.child[side(key, d)], key, d + 1)?
        };
        if node.value.is_none() && node.child.iter().any(Option::is_none) {
            *slot = node.child[0].take().or_else(|| node.child[1].take());
        }
        Some(removed)
    }
}

impl<K: PrefixKey, V> PatriciaTrie<K, V> {
    fn covering<'a>(&'a self, key: &K, strict: bool) -> impl Iterator<Item = (&'a K, &'a V)> {
        let mut next = self.root.as_deref();
        let mut start = 0;
        std::iter::from_fn(move || {
            loop {
                let node = next.take()?;
                let d = node.depth;
                if node.common(key, start) != d || (strict && d == key.prefix_len()) {
                    return None;
                }
                if d < key.prefix_len() {
                    next = node.child[side(key, d)].as_deref();
                    start = d + 1;
                }
                if let Some(pair) = node.pair() {
                    return Some(pair);
                }
            }
        })
    }
    // While following a lower bound, defer only unvisited right siblings.
    // Subtree mode discards those siblings and stops at the covering edge.
    fn walk(&self, lower: Bound<&K>, subtree: bool) -> Walk<'_, K, V> {
        let mut out = Walk { stack: Vec::new() };
        let mut next = self.root.as_deref();
        let mut start = 0;
        let (key, strict) = match lower {
            Unbounded => {
                out.stack.extend(next);
                return out;
            }
            Included(k) => (k, false),
            Excluded(k) => (k, true),
        };
        while let Some(node) = next {
            let d = node.common(key, start);
            if d == key.prefix_len() {
                if strict && d == node.depth {
                    out.children(node)
                } else {
                    out.stack.push(node)
                }
                break;
            }
            if d < node.depth {
                if !subtree && side(&node.key, d) == 1 {
                    out.stack.push(node)
                }
                break;
            }
            let dir = side(key, d);
            if !subtree && dir == 0 {
                out.stack.extend(node.child[1].as_deref())
            }
            next = node.child[dir].as_deref();
            start = d + 1;
        }
        out
    }
}
struct Walk<'a, K, V> {
    stack: Vec<&'a Node<K, V>>,
}
impl<'a, K, V> Walk<'a, K, V> {
    fn children(&mut self, node: &'a Node<K, V>) {
        self.stack
            .extend(node.child.iter().rev().filter_map(Option::as_deref))
    }
}
impl<'a, K: PrefixKey, V> Iterator for Walk<'a, K, V> {
    type Item = (&'a K, &'a V);
    fn next(&mut self) -> Option<Self::Item> {
        while let Some(node) = self.stack.pop() {
            #[cfg(test)]
            count_visit();
            self.children(node);
            if let Some(pair) = node.pair() {
                return Some(pair);
            }
        }
        None
    }
}
impl<K: PrefixKey + Clone, V> Storage for PatriciaTrie<K, V> {
    type Key = K;
    type Entry = V;
    fn len(&self) -> usize {
        self.len
    }
    fn get(&self, key: &K) -> Option<&V> {
        self.longest_match(key)
            .filter(|(k, _)| k.prefix_len() == key.prefix_len())
            .map(|(_, v)| v)
    }
    fn insert(&mut self, key: K, value: V) -> Option<V> {
        assert!(key.is_canonical(), "noncanonical prefix");
        let old = Node::put(&mut self.root, key, value, 0);
        self.len += usize::from(old.is_none());
        old
    }
    fn remove(&mut self, key: &K) -> Option<V> {
        let old = Node::delete(&mut self.root, key, 0)?;
        self.len -= 1;
        Some(old)
    }
    fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.walk(Unbounded, false)
    }
}
impl<K: PrefixKey + Clone, V> PrefixStorage for PatriciaTrie<K, V> {
    fn longest_match(&self, key: &K) -> Option<(&K, &V)> {
        self.covering(key, false).last()
    }
    fn parent<'a>(&'a self, key: &'a K) -> Option<(&'a K, &'a V)> {
        self.covering(key, true).last()
    }
    fn ancestors<'a>(&'a self, key: &'a K) -> impl Iterator<Item = (&'a K, &'a V)> {
        self.covering(key, true)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
    }
    fn descendants<'a>(&'a self, key: &'a K) -> impl Iterator<Item = (&'a K, &'a V)> {
        self.walk(Excluded(key), true)
    }
}
impl<K: PrefixKey + Clone + Ord, V> OrderedStorage for PatriciaTrie<K, V> {
    fn range<'a>(
        &'a self,
        (lower, upper): Bounds<'_, K>,
    ) -> impl Iterator<Item = (&'a K, &'a V)> + 'a {
        // The trait allows the caller to drop both endpoints immediately.
        let end = upper.cloned();
        self.walk(lower, false)
            .take_while(move |(k, _)| match &end {
                Unbounded => true,
                Included(h) => *k <= h,
                Excluded(h) => *k < h,
            })
    }
}
#[cfg(test)]
thread_local! {static VISITS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
#[cfg(test)]
fn count_visit() {
    VISITS.set(VISITS.get() + 1)
}

#[cfg(test)]
#[path = "../../../../tools/t21/check.rs"]
mod check;
