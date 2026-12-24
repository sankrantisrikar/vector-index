use crate::nearest::{Closest, Near};
use crate::{Index, squared_l2};

impl Index {
    /// Compares the query with every vector, in memory order.
    pub(crate) fn scan(&self, query: &[f32], k: usize) -> Vec<Near> {
        let mut closest = Closest::new(k);
        for (id, vector) in self.vectors.chunks_exact(self.dim).enumerate() {
            closest.offer(Near { distance: squared_l2(query, vector), id: id as u32 });
        }
        closest.take_sorted()
    }

    pub(crate) fn scan_ids(&self, query: &[f32], k: usize, ids: &[u32]) -> Vec<Near> {
        let mut closest = Closest::new(k);
        for &id in ids {
            closest.offer(Near { distance: self.to(query, id), id });
        }
        closest.take_sorted()
    }
}
