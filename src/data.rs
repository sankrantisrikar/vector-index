//! Seeded test data. The same seed gives the same bits on every platform.

use crate::random::Random;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Every component uniform in [0, 1).
    Uniform,
    /// Round clusters with uniform centres. The spread is 0.1 per component.
    Clustered { clusters: usize },
}

pub struct Dataset {
    pub dim: usize,
    pub vectors: Vec<f32>,
    /// The cluster of each vector. All zero for uniform data.
    pub clusters: Vec<u32>,
}

impl Dataset {
    pub fn len(&self) -> usize {
        self.clusters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.clusters.is_empty()
    }

    pub fn vector(&self, i: usize) -> &[f32] {
        &self.vectors[i * self.dim..(i + 1) * self.dim]
    }
}

/// `part` separates vectors (0) from queries (1, 2, ...): same distribution, other values.
pub fn generate(shape: Shape, count: usize, dim: usize, seed: u64, part: u64) -> Dataset {
    let centres = match shape {
        Shape::Uniform => vec![],
        Shape::Clustered { clusters } => {
            let mut random = Random::new(seed);
            (0..clusters * dim).map(|_| random.unit()).collect()
        }
    };
    let mut random = Random::new(Random::new(seed).next_u64() ^ (part + 1));
    let mut data = Dataset { dim, vectors: Vec::with_capacity(count * dim), clusters: Vec::with_capacity(count) };
    for _ in 0..count {
        match shape {
            Shape::Uniform => {
                data.clusters.push(0);
                data.vectors.extend((0..dim).map(|_| random.unit()));
            }
            Shape::Clustered { clusters } => {
                let cluster = random.below(clusters as u64) as usize;
                data.clusters.push(cluster as u32);
                let centre = &centres[cluster * dim..(cluster + 1) * dim];
                data.vectors.extend(centre.iter().map(|middle| middle + 0.1 * random.normal()));
            }
        }
    }
    data
}
