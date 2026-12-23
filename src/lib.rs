//! Approximate nearest neighbour search with an HNSW graph.
//!
//! The algorithm is from Malkov and Yashunin, arXiv 1603.09320. Read `insert.rs` for how the
//! graph is built, `select.rs` for how neighbours are chosen and `search.rs` for how it is used.
#![forbid(unsafe_code)]

pub mod data;
mod distance;
mod error;
mod exact;
mod graph;
mod insert;
mod nearest;
mod persist;
pub mod random;
mod search;
mod select;

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

pub use distance::squared_l2;
pub use error::Error;
pub use nearest::Near;
#[doc(hidden)]
pub use persist::repair_checksum;
pub use search::{Event, Observer, Query, Searcher, Strategy, Work};
pub use select::Selection;

use graph::Graph;
use search::Scratch;

/// Components above this are rejected, so that a squared distance can never overflow.
pub const LARGEST_COMPONENT: f32 = 1e15;
pub const LARGEST_DIMENSION: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    /// Links a new node gets per layer. The ground layer may hold twice as many.
    pub m: usize,
    /// How many candidates an insert collects before it chooses links.
    pub ef_construction: usize,
    /// Decides the level of every node.
    pub seed: u64,
    pub selection: Selection,
}

impl Default for Config {
    fn default() -> Self {
        Config { m: 16, ef_construction: 200, seed: 1, selection: Selection::Diverse }
    }
}

/// Bytes used by each part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    pub vectors: usize,
    pub links: usize,
    pub attributes: usize,
}

impl Memory {
    pub fn total(&self) -> usize {
        self.vectors + self.links + self.attributes
    }
}

/// Vectors with one integer attribute each, and the graph over them. Ids count up from 0.
pub struct Index {
    dim: usize,
    config: Config,
    vectors: Vec<f32>,
    attributes: Vec<u32>,
    by_attribute: BTreeMap<u32, Vec<u32>>,
    graph: Graph,
    /// Node -> ids of later vectors that are exactly equal to it. Those ids have no links.
    copies: BTreeMap<u32, Vec<u32>>,
    scratch: Scratch,
}

impl Index {
    pub fn new(dim: usize, config: Config) -> Result<Self, Error> {
        if dim == 0 || dim > LARGEST_DIMENSION {
            return Err(Error::Config("the dimension must be between 1 and 65536"));
        }
        if !(2..=512).contains(&config.m) {
            return Err(Error::Config("m must be between 2 and 512"));
        }
        if config.ef_construction < config.m || config.ef_construction > 1_000_000 {
            return Err(Error::Config("ef_construction must be between m and 1000000"));
        }
        Ok(Index {
            dim,
            config,
            vectors: Vec::new(),
            attributes: Vec::new(),
            by_attribute: BTreeMap::new(),
            graph: Graph::new(config.m),
            copies: BTreeMap::new(),
            scratch: Scratch::default(),
        })
    }

    /// Reserves memory for `count` more vectors, so that growing does not over-allocate.
    pub fn reserve(&mut self, count: usize) {
        self.vectors.reserve_exact(count * self.dim);
        self.attributes.reserve_exact(count);
        self.graph.reserve(count);
    }

    pub fn len(&self) -> usize {
        self.attributes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.attributes.is_empty()
    }

    pub fn dim(&self) -> usize {
        self.dim
    }

    pub fn config(&self) -> Config {
        self.config
    }

    pub fn vector(&self, id: u32) -> &[f32] {
        let start = id as usize * self.dim;
        &self.vectors[start..start + self.dim]
    }

    pub fn attribute(&self, id: u32) -> u32 {
        self.attributes[id as usize]
    }

    /// The highest layer on which this node has links.
    pub fn level(&self, id: u32) -> usize {
        self.graph.level(id)
    }

    pub fn neighbours(&self, id: u32, layer: usize) -> &[u32] {
        self.graph.neighbours(id, layer)
    }

    /// Where every search starts, if there is anything to search.
    pub fn entry(&self) -> Option<u32> {
        self.graph.entry()
    }

    pub fn memory(&self) -> Memory {
        let lists: usize = self.by_attribute.values().map(|ids| ids.capacity() * 4 + 32).sum();
        Memory {
            vectors: self.vectors.capacity() * 4,
            links: self.graph.bytes(),
            attributes: self.attributes.capacity() * 4 + lists,
        }
    }

    /// Nodes that no path from the entry point reaches on the ground layer. HNSW does not
    /// promise that there are none: dropping a link can cut a node off.
    pub fn unreachable(&self) -> usize {
        let Some(entry) = self.entry() else { return 0 };
        let mut seen = vec![false; self.len()];
        seen[entry as usize] = true;
        let mut waiting = vec![entry];
        while let Some(node) = waiting.pop() {
            for &next in self.neighbours(node, 0) {
                if !std::mem::replace(&mut seen[next as usize], true) {
                    waiting.push(next);
                }
            }
        }
        let copies: usize = self.copies.values().map(Vec::len).sum();
        seen.iter().filter(|reached| !**reached).count() - copies
    }

    fn check_vector(&self, vector: &[f32]) -> Result<(), Error> {
        if vector.len() != self.dim {
            return Err(Error::Dimension { expected: self.dim, got: vector.len() });
        }
        match vector.iter().position(|x| x.is_nan() || x.abs() > LARGEST_COMPONENT) {
            Some(position) => Err(Error::BadComponent { position, value: vector[position] }),
            None => Ok(()),
        }
    }

    /// All ids whose attribute is in the range, or `None` if there are more than `limit`.
    fn matching(&self, range: &RangeInclusive<u32>, limit: usize) -> Option<Vec<u32>> {
        if range.is_empty() {
            return Some(vec![]); // BTreeMap::range panics on a reversed range.
        }
        let lists = || self.by_attribute.range(range.clone()).map(|(_, ids)| ids);
        // Counting first makes the answer "too many" cheap.
        let mut count = 0;
        for ids in lists() {
            count += ids.len();
            if count > limit {
                return None;
            }
        }
        let mut all = Vec::with_capacity(count);
        lists().for_each(|ids| all.extend_from_slice(ids));
        Some(all)
    }

    /// The node itself and its exact copies.
    fn same_vector(&self, node: u32) -> impl Iterator<Item = u32> + '_ {
        let copies = if self.copies.is_empty() { None } else { self.copies.get(&node) };
        std::iter::once(node).chain(copies.into_iter().flatten().copied())
    }
}
