//! Strict `O(1)` exact-LRU map with a hard entry cap, zero external crates,
//! and zero `unsafe`.
//!
//! Backed by a `HashMap<K, usize>` pointing into an arena `Vec<Option<Entry>>`
//! threaded as an intrusive doubly-linked list (`head` = MRU, `tail` = LRU)
//! with a `free` slot list. Every hot and eviction operation runs in `O(1)`
//! worst-case time, `slots.len()` never exceeds `max_entries`, and callers can
//! receive replaced/evicted/drained values to drop heavy resources (`Arc`
//! segments, `mmap` handles, or large heap buffers) outside mutexes.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::hash::Hash;

struct Entry<K, V> {
    key: K,
    value: V,
    prev: Option<usize>,
    next: Option<usize>,
}

/// Values displaced by [`BoundedLruMap::insert`] so callers can drop heavy
/// values outside a mutex without blocking concurrent readers.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct InsertResult<K, V> {
    /// Previous value when updating an existing key.
    pub(super) replaced: Option<V>,
    /// Least-recently-used `(key, value)` evicted when inserting a new key at
    /// capacity.
    pub(super) evicted: Option<(K, V)>,
}

/// Exact-LRU map with a hard entry cap and `O(1)` operations across the board:
/// `get`, `get_if`, `peek`, `touch`, `contains_key`, `insert`, `evict_lru`,
/// `remove`, and `most_recent` are all `O(1)` worst-case.
pub(super) struct BoundedLruMap<K, V> {
    index: HashMap<K, usize>,
    slots: Vec<Option<Entry<K, V>>>,
    free: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    max_entries: usize,
}

impl<K, V> BoundedLruMap<K, V>
where
    K: Eq + Hash + Clone,
{
    pub(super) fn new(max_entries: usize) -> Self {
        assert!(max_entries > 0, "BoundedLruMap capacity must be non-zero");
        Self {
            index: HashMap::new(),
            slots: Vec::new(),
            free: Vec::new(),
            head: None,
            tail: None,
            max_entries,
        }
    }

    pub(super) fn max_entries(&self) -> usize {
        self.max_entries
    }

    pub(super) fn len(&self) -> usize {
        self.index.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    #[cfg(test)]
    pub(super) fn most_recent(&self) -> Option<&V> {
        self.head.map(|idx| {
            &self.slots[idx]
                .as_ref()
                .expect("head slot must be occupied")
                .value
        })
    }

    pub(super) fn contains_key<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.index.contains_key(key)
    }

    pub(super) fn peek<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let &idx = self.index.get(key)?;
        Some(
            &self.slots[idx]
                .as_ref()
                .expect("indexed slot must be occupied")
                .value,
        )
    }

    pub(super) fn get<Q>(&mut self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let &idx = self.index.get(key)?;
        self.move_to_front(idx);
        Some(
            &self.slots[idx]
                .as_ref()
                .expect("indexed slot must be occupied")
                .value,
        )
    }

    /// Single-lookup conditional get: promotes `key` to MRU and returns
    /// `Some(&V)` only when `pred` holds; otherwise leaves recency untouched.
    pub(super) fn get_if<Q>(&mut self, key: &Q, pred: impl FnOnce(&V) -> bool) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let &idx = self.index.get(key)?;
        if !pred(
            &self.slots[idx]
                .as_ref()
                .expect("indexed slot must be occupied")
                .value,
        ) {
            return None;
        }
        self.move_to_front(idx);
        Some(
            &self.slots[idx]
                .as_ref()
                .expect("indexed slot must be occupied")
                .value,
        )
    }

    pub(super) fn touch<Q>(&mut self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let Some(&idx) = self.index.get(key) else {
            return false;
        };
        self.move_to_front(idx);
        true
    }

    /// Evict and return the least-recently-used `(key, value)` in `O(1)`.
    pub(super) fn evict_lru(&mut self) -> Option<(K, V)> {
        let idx = self.tail?;
        self.unlink(idx);
        let entry = self.slots[idx].take().expect("tail slot must be occupied");
        self.index.remove(&entry.key);
        self.free.push(idx);
        Some((entry.key, entry.value))
    }

    /// Insert or update `key` in `O(1)` and promote it to MRU.
    pub(super) fn insert(&mut self, key: K, value: V) -> InsertResult<K, V> {
        if let Some(&idx) = self.index.get(&key) {
            let replaced = std::mem::replace(
                &mut self.slots[idx]
                    .as_mut()
                    .expect("indexed slot must be occupied")
                    .value,
                value,
            );
            self.move_to_front(idx);
            return InsertResult {
                replaced: Some(replaced),
                evicted: None,
            };
        }
        let evicted = if self.index.len() >= self.max_entries {
            self.evict_lru()
        } else {
            None
        };
        let entry = Entry {
            key: key.clone(),
            value,
            prev: None,
            next: None,
        };
        let idx = if let Some(slot) = self.free.pop() {
            self.slots[slot] = Some(entry);
            slot
        } else {
            let slot = self.slots.len();
            self.slots.push(Some(entry));
            slot
        };
        self.index.insert(key, idx);
        self.link_front(idx);
        InsertResult {
            replaced: None,
            evicted,
        }
    }

    pub(super) fn remove<Q>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let idx = self.index.remove(key)?;
        self.unlink(idx);
        let entry = self.slots[idx]
            .take()
            .expect("indexed slot must be occupied");
        self.free.push(idx);
        Some(entry.value)
    }

    pub(super) fn retain(&mut self, keep: impl FnMut(&K, &mut V) -> bool) {
        let _ = self.retain_collect(keep);
    }

    /// Retain entries for which `keep` returns `true` and return all removed
    /// `(key, value)` pairs so callers can drop heavy values outside a mutex.
    pub(super) fn retain_collect(
        &mut self,
        mut keep: impl FnMut(&K, &mut V) -> bool,
    ) -> Vec<(K, V)> {
        let mut removed = Vec::new();
        let mut cursor = self.head;
        while let Some(idx) = cursor {
            let next = {
                let entry = self.slots[idx]
                    .as_mut()
                    .expect("linked slot must be occupied");
                let next = entry.next;
                if keep(&entry.key, &mut entry.value) {
                    cursor = next;
                    continue;
                }
                next
            };
            self.unlink(idx);
            let entry = self.slots[idx]
                .take()
                .expect("linked slot must be occupied");
            self.index.remove(&entry.key);
            self.free.push(idx);
            removed.push((entry.key, entry.value));
            cursor = next;
        }
        removed
    }

    /// Empty the map and return all values so callers can drop them outside a
    /// mutex.
    pub(super) fn drain_values(&mut self) -> Vec<V> {
        self.index.clear();
        self.free.clear();
        self.head = None;
        self.tail = None;
        self.slots
            .drain(..)
            .flatten()
            .map(|entry| entry.value)
            .collect()
    }

    #[cfg(test)]
    pub(super) fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.slots
            .iter()
            .flatten()
            .map(|entry| (&entry.key, &entry.value))
    }

    fn unlink(&mut self, idx: usize) {
        let (prev, next) = {
            let entry = self.slots[idx]
                .as_mut()
                .expect("linked slot must be occupied");
            (entry.prev.take(), entry.next.take())
        };
        match prev {
            Some(p) => {
                self.slots[p]
                    .as_mut()
                    .expect("prev slot must be occupied")
                    .next = next;
            }
            None => self.head = next,
        }
        match next {
            Some(n) => {
                self.slots[n]
                    .as_mut()
                    .expect("next slot must be occupied")
                    .prev = prev;
            }
            None => self.tail = prev,
        }
    }

    fn link_front(&mut self, idx: usize) {
        let old_head = self.head;
        {
            let entry = self.slots[idx]
                .as_mut()
                .expect("slot to link must be occupied");
            entry.prev = None;
            entry.next = old_head;
        }
        match old_head {
            Some(h) => {
                self.slots[h]
                    .as_mut()
                    .expect("head slot must be occupied")
                    .prev = Some(idx);
            }
            None => self.tail = Some(idx),
        }
        self.head = Some(idx);
    }

    fn move_to_front(&mut self, idx: usize) {
        if self.head == Some(idx) {
            return;
        }
        self.unlink(idx);
        self.link_front(idx);
    }

    #[cfg(test)]
    fn assert_invariants(&self) {
        assert!(self.slots.len() <= self.max_entries);
        assert!(self.index.len() <= self.max_entries);
        assert_eq!(self.index.len() + self.free.len(), self.slots.len());

        let mut forward = Vec::new();
        let mut cursor = self.head;
        let mut expected_prev = None;
        while let Some(idx) = cursor {
            assert!(forward.len() < self.max_entries + 1, "cycle detected");
            let entry = self.slots[idx]
                .as_ref()
                .expect("forward slot must be occupied");
            assert_eq!(entry.prev, expected_prev);
            assert_eq!(self.index.get(&entry.key), Some(&idx));
            forward.push(idx);
            expected_prev = Some(idx);
            cursor = entry.next;
        }
        assert_eq!(expected_prev, self.tail);
        assert_eq!(forward.len(), self.index.len());

        let mut backward = Vec::new();
        let mut cursor = self.tail;
        let mut expected_next = None;
        while let Some(idx) = cursor {
            assert!(backward.len() < self.max_entries + 1, "cycle detected");
            let entry = self.slots[idx]
                .as_ref()
                .expect("backward slot must be occupied");
            assert_eq!(entry.next, expected_next);
            backward.push(idx);
            expected_next = Some(idx);
            cursor = entry.prev;
        }
        assert_eq!(expected_next, self.head);
        backward.reverse();
        assert_eq!(forward, backward);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_lru_evicts_least_recently_used_and_keeps_hot_entries() {
        let mut map = BoundedLruMap::new(3);
        assert_eq!(
            map.insert("a".to_string(), 1),
            InsertResult {
                replaced: None,
                evicted: None,
            }
        );
        assert_eq!(
            map.insert("b".to_string(), 2),
            InsertResult {
                replaced: None,
                evicted: None,
            }
        );
        assert_eq!(
            map.insert("c".to_string(), 3),
            InsertResult {
                replaced: None,
                evicted: None,
            }
        );
        map.assert_invariants();

        // Touch "a" via `get` so "b" becomes the true LRU entry.
        assert_eq!(map.get("a"), Some(&1));
        assert_eq!(map.most_recent(), Some(&1));
        map.assert_invariants();

        // Updating an existing key must return `replaced` and NOT evict.
        assert_eq!(
            map.insert("c".to_string(), 30),
            InsertResult {
                replaced: Some(3),
                evicted: None,
            }
        );
        assert_eq!(map.len(), 3);
        assert_eq!(map.most_recent(), Some(&30));
        map.assert_invariants();

        // Inserting "d" past capacity must evict "b", retaining hot "a", "c", "d".
        assert_eq!(
            map.insert("d".to_string(), 4),
            InsertResult {
                replaced: None,
                evicted: Some(("b".to_string(), 2)),
            }
        );
        assert_eq!(map.len(), 3);
        assert_eq!(map.peek("a"), Some(&1));
        assert_eq!(map.peek("b"), None);
        assert_eq!(map.peek("c"), Some(&30));
        assert_eq!(map.peek("d"), Some(&4));
        map.assert_invariants();
    }

    #[test]
    fn bounded_lru_get_if_promotes_only_when_predicate_matches() {
        let mut map = BoundedLruMap::new(2);
        map.insert("a".to_string(), 1);
        map.insert("b".to_string(), 2);

        // Failed predicate must NOT promote "a" past "b".
        assert_eq!(map.get_if("a", |v| *v == 99), None);
        assert_eq!(map.most_recent(), Some(&2));
        map.assert_invariants();

        // Matching predicate promotes "a" to MRU so "b" is evicted next.
        assert_eq!(map.get_if("a", |v| *v == 1), Some(&1));
        assert_eq!(map.most_recent(), Some(&1));
        assert_eq!(
            map.insert("c".to_string(), 3).evicted,
            Some(("b".to_string(), 2))
        );
        map.assert_invariants();
    }

    #[test]
    fn bounded_lru_remove_retain_collect_and_drain_preserve_invariants_and_slot_cap() {
        let mut map = BoundedLruMap::new(4);
        for i in 0..4 {
            map.insert(i, i * 10);
        }
        assert_eq!(map.remove(&2), Some(20));
        assert_eq!(map.len(), 3);
        map.assert_invariants();

        // Remove head (3) and tail (0) via `retain_collect`.
        let removed = map.retain_collect(|&k, _| k == 1);
        assert_eq!(removed, vec![(3, 30), (0, 0)]);
        assert_eq!(map.len(), 1);
        assert_eq!(map.most_recent(), Some(&10));
        map.assert_invariants();

        // Re-inserting many keys reuses freed slots without growing `slots` past cap.
        for i in 10..50 {
            let _ = map.insert(i, i);
            map.assert_invariants();
        }
        assert_eq!(map.len(), 4);

        let drained = map.drain_values();
        assert_eq!(drained.len(), 4);
        assert!(map.is_empty());
        map.assert_invariants();

        // Single-entry capacity edge case (`max_entries == 1`).
        let mut one = BoundedLruMap::new(1);
        assert_eq!(one.insert("x", 1).evicted, None);
        assert_eq!(one.insert("y", 2).evicted, Some(("x", 1)));
        assert_eq!(one.evict_lru(), Some(("y", 2)));
        assert_eq!(one.evict_lru(), None);
        one.assert_invariants();
    }
}
