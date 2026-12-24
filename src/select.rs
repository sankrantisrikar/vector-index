use crate::{Index, Near};

/// How a node picks its links from the candidates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    /// Links in different directions: Algorithm 4 of the paper, without its two options.
    Diverse,
    /// The closest ones: Algorithm 3. Kept to measure what Algorithm 4 is worth.
    Closest,
}

impl Index {
    /// Picks at most `limit` links from `candidates`, which are sorted, closest first.
    ///
    /// A candidate is skipped if it is closer to an already chosen link than to the new node:
    /// that link already leads there. This saves space for links to other clusters.
    pub(crate) fn select(&self, candidates: &[Near], limit: usize) -> Vec<u32> {
        let mut chosen: Vec<u32> = Vec::with_capacity(limit);
        for candidate in candidates {
            if chosen.len() == limit {
                break;
            }
            let leads_somewhere_new = self.config.selection == Selection::Closest
                || chosen.iter().all(|&link| self.between(link, candidate.id) >= candidate.distance);
            if leads_somewhere_new {
                chosen.push(candidate.id);
            }
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, Query};

    /// Three points close together on the right and one farther away on the left.
    fn chosen(selection: Selection) -> Vec<u32> {
        let config = Config { m: 2, ef_construction: 10, selection, ..Config::default() };
        let mut index = Index::new(1, config).unwrap();
        for x in [1.0, 1.1, 1.2, -3.0] {
            index.insert(&[x], 0).unwrap();
        }
        let candidates = index.searcher().search(&Query::new(&[0.0], 4)).unwrap();
        index.select(&candidates, 2)
    }

    #[test]
    fn diverse_links_reach_the_other_side() {
        assert_eq!(chosen(Selection::Diverse), [0, 3]);
        assert_eq!(chosen(Selection::Closest), [0, 1]);
    }
}
