/// SplitMix64 (Steele, Lea and Flood, 2014). Small, repeatable, and good enough for test data
/// and node levels. Not for secrets.
#[derive(Clone)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Random(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32
    }

    /// Uniform in 0..bound. The bias is below bound / 2^64.
    pub fn below(&mut self, bound: u64) -> u64 {
        ((self.next_u64() as u128 * bound as u128) >> 64) as u64
    }

    /// Close to a standard normal value: 12 uniform values have variance 1 together. It needs no
    /// logarithm or cosine, whose last bit differs between platforms.
    pub fn normal(&mut self) -> f32 {
        (0..12).map(|_| self.unit()).sum::<f32>() - 6.0
    }
}

/// The level of a node depends only on the seed and its id. Each step up has a chance of 1/m,
/// which is the paper's distribution for its recommended level factor 1/ln(m).
pub(crate) fn level(seed: u64, id: u32, m: usize) -> usize {
    let mut random = Random::new(Random::new(seed).next_u64() ^ u64::from(id));
    let mut level = 0;
    while level < crate::graph::HIGHEST_LEVEL && random.below(m as u64) == 0 {
        level += 1;
    }
    level
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_published_sequence() {
        let mut random = Random::new(1234567);
        assert_eq!(random.next_u64(), 6457827717110365317);
        assert_eq!(random.next_u64(), 3203168211198807973);
    }

    #[test]
    fn one_node_in_m_reaches_the_next_level() {
        for m in [4, 16] {
            let levels: Vec<usize> = (0..100_000).map(|id| level(7, id, m)).collect();
            for step in 1..=2 {
                let expected = 100_000.0 / (m as f64).powi(step as i32);
                let found = levels.iter().filter(|level| **level >= step).count() as f64;
                assert!((found - expected).abs() < 5.0 * expected.sqrt(), "m {m} step {step}: {found}");
            }
        }
    }

    #[test]
    fn normal_values_have_mean_zero_and_variance_one() {
        let mut random = Random::new(3);
        let values: Vec<f32> = (0..50_000).map(|_| random.normal()).collect();
        let mean = values.iter().sum::<f32>() / 50_000.0;
        let variance = values.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / 50_000.0;
        assert!(mean.abs() < 0.02 && (variance - 1.0).abs() < 0.03, "{mean} {variance}");
    }
}
