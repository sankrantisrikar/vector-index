use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// An id and its distance to the query. Closer is smaller; equal distances are ordered by id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Near {
    pub distance: f32,
    pub id: u32,
}

impl Eq for Near {}

impl Ord for Near {
    fn cmp(&self, other: &Self) -> Ordering {
        self.distance.total_cmp(&other.distance).then(self.id.cmp(&other.id))
    }
}

impl PartialOrd for Near {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Keeps the `limit` closest of everything it is offered. The worst one is on top of the heap,
/// so that it is quick to compare with and to throw out.
#[derive(Default)]
pub(crate) struct Closest {
    heap: BinaryHeap<Near>,
    limit: usize,
}

impl Closest {
    pub fn new(limit: usize) -> Self {
        Closest { heap: BinaryHeap::new(), limit }
    }

    pub fn reset(&mut self, limit: usize) {
        self.heap.clear();
        self.limit = limit;
    }

    #[inline]
    pub fn would_keep(&self, near: Near) -> bool {
        self.heap.len() < self.limit || self.heap.peek().is_some_and(|worst| near < *worst)
    }

    /// Nothing at this distance or farther can improve a full collection.
    #[inline]
    pub fn is_beyond(&self, near: Near) -> bool {
        self.heap.len() == self.limit && self.heap.peek().is_some_and(|worst| near > *worst)
    }

    #[inline]
    pub fn offer(&mut self, near: Near) {
        if self.would_keep(near) {
            if self.heap.len() == self.limit {
                self.heap.pop();
            }
            self.heap.push(near);
        }
    }

    /// Empties the collection, closest first.
    pub fn take_sorted(&mut self) -> Vec<Near> {
        let mut all: Vec<Near> = self.heap.drain().collect();
        all.sort_unstable();
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_closest_and_breaks_ties_by_id() {
        let mut closest = Closest::new(3);
        for (distance, id) in [(5.0, 0), (1.0, 9), (1.0, 2), (7.0, 1), (1.0, 4)] {
            closest.offer(Near { distance, id });
        }
        let ids: Vec<u32> = closest.take_sorted().iter().map(|near| near.id).collect();
        assert_eq!(ids, [2, 4, 9]);
    }

    #[test]
    fn a_limit_of_zero_keeps_nothing() {
        let mut closest = Closest::new(0);
        closest.offer(Near { distance: 1.0, id: 1 });
        assert!(closest.take_sorted().is_empty());
    }
}
