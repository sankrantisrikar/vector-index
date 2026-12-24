#![allow(dead_code)]
use std::ops::RangeInclusive;

use vector_index::data::{Dataset, Shape, generate};
use vector_index::{Config, Index, Near, Query, Strategy, squared_l2};

pub const CLUSTERED: Shape = Shape::Clustered { clusters: 30 };

pub fn build(data: &Dataset, config: Config) -> Index {
    let mut index = Index::new(data.dim, config).unwrap();
    for i in 0..data.len() {
        index.insert(data.vector(i), attribute(i)).unwrap();
    }
    index
}

/// Spreads 0..1000 evenly over the ids, so `0..=9` matches one percent.
pub fn attribute(i: usize) -> u32 {
    (i as u32).wrapping_mul(2_654_435_761) % 1000
}

pub fn small(shape: Shape, seed: u64) -> (Index, Dataset) {
    let config = Config { seed, ef_construction: 100, ..Config::default() };
    (build(&generate(shape, 3000, 16, seed, 0), config), generate(shape, 100, 16, seed, 1))
}

/// Exact search in the most obvious way, sharing nothing with the index but the distance.
pub fn plain_exact(index: &Index, query: &[f32], k: usize, range: RangeInclusive<u32>) -> Vec<Near> {
    let mut all: Vec<Near> = (0..index.len() as u32)
        .filter(|id| range.contains(&index.attribute(*id)))
        .map(|id| Near { distance: squared_l2(query, index.vector(id)), id })
        .collect();
    all.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap().then(a.id.cmp(&b.id)));
    all.truncate(k);
    all
}

/// The share of the right answers that the index finds, over all queries.
pub fn recall(index: &Index, queries: &Dataset, ef: usize, range: RangeInclusive<u32>, strategy: Strategy) -> f64 {
    let mut searcher = index.searcher();
    let (mut found, mut wanted) = (0, 0);
    for i in 0..queries.len() {
        let truth = plain_exact(index, queries.vector(i), 10, range.clone());
        let query = Query::new(queries.vector(i), 10).effort(ef).filter(range.clone()).strategy(strategy);
        let answer = searcher.search(&query).unwrap();
        wanted += truth.len();
        found += truth.iter().filter(|near| answer.contains(near)).count();
    }
    found as f64 / wanted as f64
}
