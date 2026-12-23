//! The benchmark data: vectors, attributes and queries.

use std::error::Error;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::Path;

use vector_index::data::{Dataset, Shape, generate};
use vector_index::random::Random;
use vector_index::{Config, Index};

pub const SEED: u64 = 2026;
/// Attributes are spread evenly over 0..ATTRIBUTES, so a range of a tenth of them matches a
/// tenth of the vectors.
pub const ATTRIBUTES: u64 = 10_000;
const FASHION: &str = "data/fashion-mnist";

pub struct Named {
    pub name: &'static str,
    pub about: String,
    pub base: Dataset,
    pub queries: Dataset,
}

pub fn clustered() -> Named {
    synthetic("clustered", Shape::Clustered { clusters: 1000 }, "1,000 round clusters, synthetic")
}

pub fn uniform() -> Named {
    synthetic("uniform", Shape::Uniform, "independent uniform components, synthetic")
}

fn synthetic(name: &'static str, shape: Shape, about: &str) -> Named {
    let (count, dim) = (100_000, 64);
    Named {
        name,
        about: about.into(),
        base: generate(shape, count, dim, SEED, 0),
        queries: generate(shape, 1000, dim, SEED, 1),
    }
}

/// The 60,000 training images, and the first 1,000 test images as queries. The label of an image
/// (0 to 9) is kept as its cluster.
pub fn fashion() -> Result<Named, Box<dyn Error>> {
    if !Path::new(FASHION).exists() {
        return Err("Fashion-MNIST is missing. Run scripts/download_fashion_mnist.sh first.".into());
    }
    let mut base = images("train-images-idx3-ubyte", 60_000)?;
    let labels = fs::read(Path::new(FASHION).join("train-labels-idx1-ubyte"))?;
    base.clusters = labels[8..].iter().map(|label| u32::from(*label)).collect();
    Ok(Named {
        name: "fashion-mnist",
        about: "images of clothes, real".into(),
        base,
        queries: images("t10k-images-idx3-ubyte", 1000)?,
    })
}

/// The IDX format: a 16-byte header, then one byte per pixel.
fn images(file: &str, count: usize) -> Result<Dataset, Box<dyn Error>> {
    let bytes = fs::read(Path::new(FASHION).join(file))?;
    let pixels = bytes.get(16..16 + count * 784).ok_or("the image file is too short")?;
    let vectors = pixels.iter().map(|pixel| f32::from(*pixel)).collect();
    Ok(Dataset { dim: 784, vectors, clusters: vec![0; count] })
}

pub fn random_attributes(count: usize) -> Vec<u32> {
    let mut random = Random::new(SEED + 1);
    (0..count).map(|_| random.below(ATTRIBUTES) as u32).collect()
}

pub fn build(data: &Dataset, attributes: &[u32], config: Config) -> Index {
    let mut index = Index::new(data.dim, config).expect("the benchmark settings are valid");
    index.reserve(data.len());
    for (i, attribute) in attributes.iter().enumerate() {
        index.insert(data.vector(i), *attribute).expect("the benchmark data is valid");
    }
    index
}

/// Writes the vectors for the comparison script: raw little-endian 32-bit floats.
pub fn export(data: &Dataset, path: &str) -> std::io::Result<()> {
    let mut file = BufWriter::new(fs::File::create(path)?);
    for value in &data.vectors {
        file.write_all(&value.to_le_bytes())?;
    }
    file.flush()
}
