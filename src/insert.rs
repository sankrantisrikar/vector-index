use crate::nearest::Near;
use crate::random::level;
use crate::search::{Everything, Silent};
use crate::{Error, Index, squared_l2};

impl Index {
    /// Adds a vector and returns its id. On an error the index is unchanged.
    pub fn insert(&mut self, vector: &[f32], attribute: u32) -> Result<u32, Error> {
        self.check_vector(vector)?;
        let id = u32::try_from(self.len()).ok().filter(|id| *id < u32::MAX).ok_or(Error::Full)?;
        let level = level(self.config.seed, id, self.config.m);
        let found = self.find_places(vector, level);
        self.vectors.extend_from_slice(vector);
        self.attributes.push(attribute);
        self.by_attribute.entry(attribute).or_default().push(id);

        let twin = found.first().and_then(|ground| ground.first()).filter(|near| near.distance == 0.0);
        if let Some(twin) = twin {
            self.graph.add_node(0);
            self.copies.entry(twin.id).or_default().push(id);
            return Ok(id);
        }
        self.graph.add_node(level);
        for (layer, candidates) in found.iter().enumerate() {
            self.connect(id, layer, candidates);
        }
        if self.entry().is_none_or(|entry| level > self.graph.level(entry)) {
            self.graph.set_entry(id);
        }
        Ok(id)
    }

    /// The closest existing nodes on each layer that the new node will be on, ground first.
    fn find_places(&mut self, vector: &[f32], level: usize) -> Vec<Vec<Near>> {
        let Some(entry) = self.entry() else { return vec![] };
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.prepare(self.len());
        let top = self.graph.level(entry);
        let mut nearest = vec![Near { distance: self.to(vector, entry), id: entry }];
        let mut found = Vec::new();
        for layer in (0..=top).rev() {
            let ef = if layer > level { 1 } else { self.config.ef_construction };
            nearest = self.walk(vector, &nearest, ef, layer, &Everything, &mut scratch, &mut Silent);
            if layer <= level {
                found.push(nearest.clone());
            }
        }
        found.reverse();
        self.scratch = scratch;
        found
    }

    /// Links the new node to the best candidates, and each of them back to it.
    fn connect(&mut self, id: u32, layer: usize, candidates: &[Near]) {
        let links = self.select(candidates, self.config.m);
        self.graph.set_neighbours(id, layer, &links);
        for link in links {
            self.link_back(link, id, layer);
        }
    }

    fn link_back(&mut self, node: u32, new: u32, layer: usize) {
        let mut links = self.graph.neighbours(node, layer).to_vec();
        links.push(new);
        let capacity = self.graph.capacity(layer);
        if links.len() > capacity {
            let mut candidates: Vec<Near> =
                links.iter().map(|&id| Near { distance: self.between(node, id), id }).collect();
            candidates.sort_unstable();
            links = self.select(&candidates, capacity);
        }
        self.graph.set_neighbours(node, layer, &links);
    }

    #[inline]
    pub(crate) fn to(&self, query: &[f32], id: u32) -> f32 {
        squared_l2(query, self.vector(id))
    }

    pub(crate) fn between(&self, a: u32, b: u32) -> f32 {
        squared_l2(self.vector(a), self.vector(b))
    }
}
