use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ops::RangeInclusive;

use crate::nearest::{Closest, Near};
use crate::{Error, Index};

/// How a filtered search is done. Without a filter, only `Exact` differs from the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    /// Compare with every matching vector. Always right.
    Exact,
    /// Search as if there were no filter, then drop what does not match. If fewer than k are
    /// left, search again with twice the effort.
    Post,
    /// Walk through all vectors, but count only matching ones as found.
    Through,
    /// Walk only on matching vectors, and look past the others at their neighbours.
    TwoHop,
    /// `Exact` if few vectors match, otherwise `Through`.
    Auto,
}

#[derive(Clone, Debug)]
pub struct Query<'a> {
    pub vector: &'a [f32],
    pub k: usize,
    /// Search effort: how many of the closest nodes to keep while walking. At least k is used.
    pub ef: usize,
    /// Only vectors whose attribute is in this range may be returned.
    pub filter: Option<RangeInclusive<u32>>,
    pub strategy: Strategy,
}

impl<'a> Query<'a> {
    pub fn new(vector: &'a [f32], k: usize) -> Self {
        Query { vector, k, ef: 64, filter: None, strategy: Strategy::Auto }
    }

    pub fn effort(mut self, ef: usize) -> Self {
        self.ef = ef;
        self
    }

    pub fn filter(mut self, range: RangeInclusive<u32>) -> Self {
        self.filter = Some(range);
        self
    }

    pub fn strategy(mut self, strategy: Strategy) -> Self {
        self.strategy = strategy;
        self
    }
}

/// What the last search cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// Vectors compared with the query.
    pub distances: usize,
    /// Nodes whose neighbour list was read.
    pub hops: usize,
    /// The search compared with every matching vector.
    pub exact: bool,
}

/// One thing that happened during a search, for drawing it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Start { layer: usize, node: u32 },
    Expand { layer: usize, node: u32 },
    Compare { layer: usize, near: Near },
}

/// Watches a search. A search without an observer pays nothing for it, because the compiler
/// removes the calls to `Silent`.
pub trait Observer {
    fn see(&mut self, event: Event);
}

pub(crate) struct Silent;

impl Observer for Silent {
    #[inline]
    fn see(&mut self, _: Event) {}
}

impl Observer for Vec<Event> {
    fn see(&mut self, event: Event) {
        self.push(event);
    }
}

/// Decides which nodes a walk may return.
pub(crate) trait Accept {
    fn accepts(&self, index: &Index, node: u32) -> bool;
}

pub(crate) struct Everything;

impl Accept for Everything {
    #[inline]
    fn accepts(&self, _: &Index, _: u32) -> bool {
        true
    }
}

impl Accept for RangeInclusive<u32> {
    #[inline]
    fn accepts(&self, index: &Index, node: u32) -> bool {
        index.same_vector(node).any(|id| self.contains(&index.attribute(id)))
    }
}

/// Working memory that is reused between searches. A node was visited in this walk if its mark
/// equals `round`, so starting a new walk does not clear the array.
#[derive(Default)]
pub(crate) struct Scratch {
    marks: Vec<u32>,
    round: u32,
    waiting: BinaryHeap<Reverse<Near>>,
    found: Closest,
    pub work: Work,
}

impl Scratch {
    pub fn prepare(&mut self, nodes: usize) {
        self.marks.resize(nodes, 0);
        self.work = Work::default();
    }

    fn start_round(&mut self, ef: usize) {
        self.waiting.clear();
        self.found.reset(ef);
        self.round = self.round.wrapping_add(1);
        if self.round == 0 {
            self.marks.fill(0);
            self.round = 1;
        }
    }

    #[inline]
    fn first_visit(&mut self, node: u32) -> bool {
        std::mem::replace(&mut self.marks[node as usize], self.round) != self.round
    }

    #[inline]
    fn visited(&self, node: u32) -> bool {
        self.marks[node as usize] == self.round
    }

    /// The closest node that is still waiting, unless it cannot improve the result any more.
    fn next(&mut self) -> Option<u32> {
        let Reverse(near) = self.waiting.pop()?;
        if self.found.is_beyond(near) {
            return None;
        }
        self.work.hops += 1;
        Some(near.id)
    }
}

impl Index {
    /// Working memory for one thread. Many searchers can use the same index at once.
    pub fn searcher(&self) -> Searcher<'_> {
        Searcher { index: self, scratch: Scratch::default() }
    }

    /// Best-first search on one layer: Algorithm 2 of the paper. Returns up to `ef` accepted
    /// nodes, closest first. Nodes that are not accepted are still walked through.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn walk(
        &self,
        query: &[f32],
        starts: &[Near],
        ef: usize,
        layer: usize,
        accept: &impl Accept,
        scratch: &mut Scratch,
        observer: &mut impl Observer,
    ) -> Vec<Near> {
        scratch.start_round(ef);
        for &start in starts {
            self.start_at(start, layer, accept, scratch, observer);
        }
        while let Some(node) = scratch.next() {
            observer.see(Event::Expand { layer, node });
            for &next in self.neighbours(node, layer) {
                if scratch.first_visit(next) {
                    let near = self.compare(query, next, layer, scratch, observer);
                    if scratch.found.would_keep(near) {
                        scratch.waiting.push(Reverse(near));
                        if accept.accepts(self, next) {
                            scratch.found.offer(near);
                        }
                    }
                }
            }
        }
        scratch.found.take_sorted()
    }

    /// The same search on the ground layer, but the query is compared only with accepted nodes.
    /// Behind a neighbour that is not accepted, its own neighbours are looked at.
    fn walk_two_hop(
        &self,
        query: &[f32],
        start: Near,
        ef: usize,
        accept: &impl Accept,
        scratch: &mut Scratch,
        observer: &mut impl Observer,
    ) -> Vec<Near> {
        scratch.start_round(ef);
        self.start_at(start, 0, accept, scratch, observer);
        let mut reachable = Vec::new();
        while let Some(node) = scratch.next() {
            observer.see(Event::Expand { layer: 0, node });
            self.accepted_around(node, accept, scratch, &mut reachable);
            for next in reachable.drain(..) {
                let near = self.compare(query, next, 0, scratch, observer);
                if scratch.found.would_keep(near) {
                    scratch.waiting.push(Reverse(near));
                    scratch.found.offer(near);
                }
            }
        }
        scratch.found.take_sorted()
    }

    /// Collects the new accepted nodes one step away, and two steps away behind the others.
    fn accepted_around(&self, node: u32, accept: &impl Accept, scratch: &mut Scratch, out: &mut Vec<u32>) {
        for &next in self.neighbours(node, 0) {
            if !scratch.first_visit(next) {
                continue;
            }
            if accept.accepts(self, next) {
                out.push(next);
                continue;
            }
            for &second in self.neighbours(next, 0) {
                if !scratch.visited(second) && accept.accepts(self, second) {
                    scratch.first_visit(second);
                    out.push(second);
                }
            }
        }
    }

    fn start_at(
        &self,
        start: Near,
        layer: usize,
        accept: &impl Accept,
        scratch: &mut Scratch,
        observer: &mut impl Observer,
    ) {
        observer.see(Event::Start { layer, node: start.id });
        scratch.first_visit(start.id);
        scratch.waiting.push(Reverse(start));
        if accept.accepts(self, start.id) {
            scratch.found.offer(start);
        }
    }

    #[inline]
    fn compare(
        &self,
        query: &[f32],
        node: u32,
        layer: usize,
        scratch: &mut Scratch,
        observer: &mut impl Observer,
    ) -> Near {
        let near = Near { distance: self.to(query, node), id: node };
        scratch.work.distances += 1;
        observer.see(Event::Compare { layer, near });
        near
    }
}

/// Searches one index from one thread.
pub struct Searcher<'a> {
    index: &'a Index,
    scratch: Scratch,
}

impl Searcher<'_> {
    pub fn search(&mut self, query: &Query) -> Result<Vec<Near>, Error> {
        self.search_observed(query, &mut Silent)
    }

    /// What the last search cost.
    pub fn work(&self) -> Work {
        self.scratch.work
    }

    /// The k closest matching vectors, closest first. Fewer if fewer match or were found.
    pub fn search_observed(&mut self, query: &Query, observer: &mut impl Observer) -> Result<Vec<Near>, Error> {
        self.index.check_vector(query.vector)?;
        self.scratch.prepare(self.index.len());
        let Some(entry) = self.index.entry() else { return Ok(vec![]) };
        if query.k == 0 {
            return Ok(vec![]);
        }
        if query.strategy == Strategy::Exact {
            return Ok(self.exact(query));
        }
        let ef = query.ef.max(query.k).min(self.index.len());
        let Some(range) = &query.filter else {
            let start = self.descend(query.vector, entry, observer);
            let nodes = self.index.walk(query.vector, &[start], ef, 0, &Everything, &mut self.scratch, observer);
            return Ok(self.answer(nodes, query));
        };
        if query.strategy == Strategy::Auto {
            return Ok(self.auto(query, range, ef, entry, observer));
        }
        let start = self.descend(query.vector, entry, observer);
        let (index, scratch) = (self.index, &mut self.scratch);
        let nodes = match query.strategy {
            Strategy::Through => index.walk(query.vector, &[start], ef, 0, range, scratch, observer),
            Strategy::TwoHop => index.walk_two_hop(query.vector, start, ef, range, scratch, observer),
            _ => return Ok(self.post(query, ef, start, observer)),
        };
        Ok(self.answer(nodes, query))
    }

    /// Greedy search from the top layer down to layer 1. Finds a good place to start on layer 0.
    fn descend(&mut self, query: &[f32], entry: u32, observer: &mut impl Observer) -> Near {
        let mut nearest = Near { distance: self.index.to(query, entry), id: entry };
        self.scratch.work.distances += 1;
        for layer in (1..=self.index.level(entry)).rev() {
            nearest = self.index.walk(query, &[nearest], 1, layer, &Everything, &mut self.scratch, observer)[0];
        }
        nearest
    }

    fn post(&mut self, query: &Query, mut ef: usize, start: Near, observer: &mut impl Observer) -> Vec<Near> {
        loop {
            let nodes = self.index.walk(query.vector, &[start], ef, 0, &Everything, &mut self.scratch, observer);
            let answer = self.answer(nodes, query);
            if answer.len() == query.k || ef >= self.index.len() {
                return answer;
            }
            ef = (2 * ef).min(self.index.len());
        }
    }

    fn auto(
        &mut self,
        query: &Query,
        range: &RangeInclusive<u32>,
        ef: usize,
        entry: u32,
        observer: &mut impl Observer,
    ) -> Vec<Near> {
        if let Some(ids) = self.index.matching(range, exact_limit(ef, self.index.len())) {
            return self.exact_among(&ids, query);
        }
        let start = self.descend(query.vector, entry, observer);
        let nodes = self.index.walk(query.vector, &[start], ef, 0, range, &mut self.scratch, observer);
        let answer = self.answer(nodes, query);
        // More than k vectors match, so a short answer means that no path leads to them.
        if answer.len() < query.k { self.exact(query) } else { answer }
    }

    /// Turns nodes into the k closest matching ids. A node stands for all its exact copies.
    fn answer(&self, nodes: Vec<Near>, query: &Query) -> Vec<Near> {
        let matches = |id: u32| query.filter.as_ref().is_none_or(|range| range.contains(&self.index.attribute(id)));
        let mut answer: Vec<Near> = nodes
            .iter()
            .flat_map(|node| self.index.same_vector(node.id).map(|id| Near { id, ..*node }))
            .filter(|near| matches(near.id))
            .collect();
        answer.sort_unstable();
        answer.truncate(query.k);
        answer
    }

    fn exact(&mut self, query: &Query) -> Vec<Near> {
        match query.filter.as_ref().and_then(|range| self.index.matching(range, usize::MAX)) {
            Some(ids) => self.exact_among(&ids, query),
            None => {
                self.count_exact(self.index.len());
                self.index.scan(query.vector, query.k)
            }
        }
    }

    fn exact_among(&mut self, ids: &[u32], query: &Query) -> Vec<Near> {
        self.count_exact(ids.len());
        self.index.scan_ids(query.vector, query.k, ids)
    }

    fn count_exact(&mut self, compared: usize) {
        self.scratch.work.distances += compared;
        self.scratch.work.exact = true;
    }
}

/// `Auto` scans if at most this many vectors match.
///
/// With n vectors of which m match, a walk makes about 7 * ef * n / m comparisons, and each takes
/// about 4 times as long as in a scan, which reads memory in order. A scan makes m comparisons.
/// Both numbers are from `results/tune.json`. The scan is cheaper while m * m < 28 * ef * n.
fn exact_limit(ef: usize, vectors: usize) -> usize {
    let limit = (28.0 * ef as f64 * vectors as f64).sqrt() as usize;
    limit.max(ef)
}
