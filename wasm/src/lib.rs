//! The index behind the demo page. `Demo` is ordinary Rust and is tested natively. The page
//! calls the functions in `exports`, which only pass numbers in and JSON text out.
#![deny(unsafe_code)]

use std::fmt::Write;

use vector_index::data::{Dataset, Shape, generate};
use vector_index::random::Random;
use vector_index::{Config, Event, Index, Query, Strategy};

const POINTS: usize = 500;
const LARGE: usize = 20_000;
const LARGE_DIM: usize = 64;
const K: usize = 10;

pub struct Demo {
    /// 500 points in the plane, for drawing.
    map: Index,
    /// 20,000 vectors with 64 dimensions, for measuring.
    large: Index,
    base: Dataset,
    queries: Dataset,
}

fn strategy(number: u32) -> Strategy {
    [Strategy::Exact, Strategy::Post, Strategy::Through, Strategy::TwoHop, Strategy::Auto][number.min(4) as usize]
}

/// Attributes are 0..100, so this many percent of the vectors match. 100 means no filter.
fn filtered(query: Query<'_>, percent: u32) -> Query<'_> {
    if percent >= 100 { query } else { query.filter(0..=percent.max(1) - 1) }
}

impl Demo {
    pub fn new(shape: Shape) -> Self {
        let large_config = Config { ef_construction: 100, ..Config::default() };
        Demo {
            map: map(),
            large: Index::new(LARGE_DIM, large_config).expect("valid settings"),
            base: generate(shape, LARGE, LARGE_DIM, 5, 0),
            queries: generate(shape, 100, LARGE_DIM, 5, 1),
        }
    }

    /// Adds some of the large set, so that the page can show progress. Returns how many are in.
    pub fn grow(&mut self, count: usize) -> usize {
        for i in self.large.len()..(self.large.len() + count).min(LARGE) {
            self.large.insert(self.base.vector(i), (i % 100) as u32).expect("valid data");
        }
        self.large.len()
    }

    /// `[x, y, level, attribute]` for each point, and the links of each layer.
    pub fn map_json(&self) -> String {
        let ids = 0..self.map.len() as u32;
        let points = ids.clone().map(|id| {
            let (at, level) = (self.map.vector(id), self.map.level(id));
            format!("[{},{},{},{}]", at[0], at[1], level, self.map.attribute(id))
        });
        let top = self.map.entry().map_or(0, |entry| self.map.level(entry));
        let layers = (0..=top).map(|layer| {
            let links = ids
                .clone()
                .filter(|id| self.map.level(*id) >= layer)
                .flat_map(|id| self.map.neighbours(id, layer).iter().map(move |other| format!("[{id},{other}]")));
            format!("[{}]", join(links))
        });
        format!("{{\"points\":[{}],\"links\":[{}]}}", join(points), join(layers))
    }

    /// The answer, the right answer, the cost, and every step: `[kind, layer, node]` with kind
    /// 0 for a start, 1 for a comparison and 2 for reading the links of a node.
    pub fn search_json(&self, x: f32, y: f32, ef: usize, percent: u32, strategy_number: u32) -> String {
        let vector = [x, y];
        let query = filtered(Query::new(&vector, K).effort(ef), percent);
        let mut searcher = self.map.searcher();
        let Ok(right) = searcher.search(&query.clone().strategy(Strategy::Exact)) else {
            return "{\"error\":\"the query is not a point\"}".into();
        };
        let mut events: Vec<Event> = vec![];
        let answer =
            searcher.search_observed(&query.strategy(strategy(strategy_number)), &mut events).unwrap_or_default();
        let work = searcher.work();
        let steps = events.iter().map(|event| match event {
            Event::Start { layer, node } => format!("[0,{layer},{node}]"),
            Event::Compare { layer, near } => format!("[1,{layer},{}]", near.id),
            Event::Expand { layer, node } => format!("[2,{layer},{node}]"),
        });
        format!(
            "{{\"answer\":[{}],\"right\":[{}],\"distances\":{},\"scanned\":{},\"steps\":[{}]}}",
            join(answer.iter().map(|near| near.id)),
            join(right.iter().map(|near| near.id)),
            work.distances,
            work.exact,
            join(steps),
        )
    }

    /// Runs the 100 queries on the large set. Returns recall and the average comparisons.
    pub fn quality_json(&self, ef: usize, percent: u32, strategy_number: u32) -> String {
        let mut searcher = self.large.searcher();
        let (mut found, mut wanted, mut distances) = (0, 0, 0);
        for i in 0..self.queries.len() {
            let query = filtered(Query::new(self.queries.vector(i), K).effort(ef), percent);
            let right = searcher.search(&query.clone().strategy(Strategy::Exact)).unwrap_or_default();
            let answer = searcher.search(&query.strategy(strategy(strategy_number))).unwrap_or_default();
            found += answer.iter().filter(|near| right.contains(near)).count();
            wanted += right.len();
            distances += searcher.work().distances;
        }
        let queries = self.queries.len();
        format!(
            "{{\"vectors\":{},\"queries\":{queries},\"found\":{found},\"wanted\":{wanted},\"distances\":{}}}",
            self.large.len(),
            distances / queries,
        )
    }

    /// The same searches without anything else, for the page to time.
    pub fn run_all(&self, ef: usize, percent: u32, strategy_number: u32) -> usize {
        let mut searcher = self.large.searcher();
        (0..self.queries.len())
            .map(|i| {
                let query = filtered(Query::new(self.queries.vector(i), K).effort(ef), percent);
                searcher.search(&query.strategy(strategy(strategy_number))).unwrap_or_default().len()
            })
            .sum()
    }

    /// One number for both graphs and a set of answers. A browser and a native build must agree.
    pub fn fingerprint(&self) -> u32 {
        let mut bytes = self.map.to_bytes();
        bytes.extend(self.large.to_bytes());
        for strategy in 0..5 {
            bytes.extend(self.search_json(0.4, 0.6, 12, 30, strategy).bytes());
            bytes.extend(self.quality_json(32, 30, strategy).bytes());
        }
        bytes.iter().fold(0x811C_9DC5, |hash, byte| (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193))
    }
}

fn map() -> Index {
    let config = Config { m: 6, ef_construction: 16, seed: 27, ..Config::default() };
    let mut index = Index::new(2, config).expect("valid settings");
    let mut random = Random::new(12);
    let centres: Vec<[f32; 2]> = (0..9).map(|_| [0.12 + 0.76 * random.unit(), 0.12 + 0.76 * random.unit()]).collect();
    while index.len() < POINTS {
        let centre = centres[random.below(9) as usize];
        let point = centre.map(|middle| middle + 0.05 * random.normal());
        if point.iter().all(|x| (0.0..=1.0).contains(x)) {
            index.insert(&point, random.below(100) as u32).expect("valid data");
        }
    }
    index
}

fn join(items: impl Iterator<Item = impl std::fmt::Display>) -> String {
    let mut text = String::new();
    for (i, item) in items.enumerate() {
        let comma = if i == 0 { "" } else { "," };
        write!(text, "{comma}{item}").expect("writing to a string cannot fail");
    }
    text
}

/// The functions that JavaScript sees. `no_mangle` counts as unsafe because two functions with
/// one name would clash. There is no unsafe block: the page only reads the reply's memory.
#[allow(unsafe_code)]
mod exports {
    use super::*;
    use std::sync::Mutex;

    static DEMO: Mutex<Option<Demo>> = Mutex::new(None);
    static REPLY: Mutex<String> = Mutex::new(String::new());

    fn reply(make: impl Fn(&Demo) -> String) -> *const u8 {
        let text = DEMO.lock().unwrap().as_ref().map(make).unwrap_or_default();
        let mut reply = REPLY.lock().unwrap();
        *reply = text;
        reply.as_ptr()
    }

    #[unsafe(no_mangle)]
    extern "C" fn reply_length() -> usize {
        REPLY.lock().unwrap().len()
    }

    /// Shape 0 is clustered, everything else is uniform.
    #[unsafe(no_mangle)]
    extern "C" fn setup(shape: u32) {
        let shape = if shape == 0 { Shape::Clustered { clusters: 50 } } else { Shape::Uniform };
        *DEMO.lock().unwrap() = Some(Demo::new(shape));
    }

    #[unsafe(no_mangle)]
    extern "C" fn grow(count: usize) -> usize {
        DEMO.lock().unwrap().as_mut().map_or(0, |demo| demo.grow(count))
    }

    #[unsafe(no_mangle)]
    extern "C" fn map_json() -> *const u8 {
        reply(Demo::map_json)
    }

    #[unsafe(no_mangle)]
    extern "C" fn search_json(x: f32, y: f32, ef: usize, percent: u32, strategy: u32) -> *const u8 {
        reply(|demo| demo.search_json(x, y, ef, percent, strategy))
    }

    #[unsafe(no_mangle)]
    extern "C" fn quality_json(ef: usize, percent: u32, strategy: u32) -> *const u8 {
        reply(|demo| demo.quality_json(ef, percent, strategy))
    }

    #[unsafe(no_mangle)]
    extern "C" fn run_all(ef: usize, percent: u32, strategy: u32) -> usize {
        DEMO.lock().unwrap().as_ref().map_or(0, |demo| demo.run_all(ef, percent, strategy))
    }

    #[unsafe(no_mangle)]
    extern "C" fn fingerprint() -> u32 {
        DEMO.lock().unwrap().as_ref().map_or(0, Demo::fingerprint)
    }
}
