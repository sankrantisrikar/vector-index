//! The experiments. Each one writes one file in `results/`.

use std::error::Error;
use std::fs;
use std::time::Instant;

use serde_json::{Value, json};
use vector_index::data::{Dataset, Shape, generate};
use vector_index::{Config, Index, Query, Selection, Strategy};

use crate::datasets::{self, ATTRIBUTES, Named, SEED, build, random_attributes};
use crate::measure::{Filter, K, environment, measure, round, truth};

type Outcome = Result<(), Box<dyn Error>>;

const EFFORTS: [usize; 7] = [10, 20, 40, 80, 160, 320, 640];

pub fn run(name: &str) -> Outcome {
    let environment = environment();
    let start = Instant::now();
    let mut result = match name {
        "recall" => recall()?,
        "filter" => filter()?,
        "tune" => tune(),
        "dimensions" => dimensions(),
        "selection" => selection(),
        "threads" => threads(),
        _ => return Err(format!("unknown experiment: {name}").into()),
    };
    result["environment"] = environment;
    result["seconds"] = json!(start.elapsed().as_secs());
    fs::create_dir_all("results")?;
    let path = format!("results/{name}.json");
    fs::write(&path, serde_json::to_string_pretty(&result)? + "\n")?;
    println!("wrote {path} after {} s", start.elapsed().as_secs());
    Ok(())
}

fn timed_build(data: &Dataset, attributes: &[u32], config: Config) -> (Index, Value) {
    let start = Instant::now();
    let index = build(data, attributes, config);
    let seconds = start.elapsed().as_secs_f64();
    let memory = index.memory();
    let facts = json!({
        "m": config.m,
        "ef_construction": config.ef_construction,
        "build_seconds": round(seconds, 2),
        "vector_mb": round(memory.vectors as f64 / 1e6, 1),
        "link_mb": round(memory.links as f64 / 1e6, 1),
        "attribute_mb": round(memory.attributes as f64 / 1e6, 1),
        "file_mb": round(index.to_bytes().len() as f64 / 1e6, 1),
        "unreachable_nodes": index.unreachable(),
    });
    (index, facts)
}

/// Recall against speed, without a filter.
fn recall() -> Result<Value, Box<dyn Error>> {
    let mut sets = vec![];
    for Named { name, about, base, queries } in [datasets::clustered(), datasets::uniform(), datasets::fashion()?] {
        println!("{name}: building");
        fs::create_dir_all("data/export")?;
        datasets::export(&base.vectors, &format!("data/export/{name}.base.f32"))?;
        datasets::export(&queries.vectors, &format!("data/export/{name}.queries.f32"))?;
        let (index, build) = timed_build(&base, &vec![0; base.len()], Config::default());
        let right = truth(&index, &queries, &None);
        let last: Vec<f32> = right.iter().map(|right| right[K - 1].distance).collect();
        datasets::export(&last, &format!("data/export/{name}.last.f32"))?;
        let exact = measure(&index, &queries, &right, 0, &None, Strategy::Exact);
        let points: Vec<Value> =
            EFFORTS.iter().map(|ef| measure(&index, &queries, &right, *ef, &None, Strategy::Through)).collect();
        for point in &points {
            println!("  ef {} recall {} qps {}", point["ef"], point["recall"], point["qps"]);
        }
        sets.push(json!({
            "name": name, "about": about, "vectors": base.len(), "dim": base.dim,
            "build": build, "exact": exact, "points": points,
        }));
    }
    Ok(json!({ "sets": sets }))
}

const GRAPH_STRATEGIES: [(&str, Strategy); 3] =
    [("post", Strategy::Post), ("through", Strategy::Through), ("two-hop", Strategy::TwoHop)];

/// Every strategy at every effort, for filters that match more or less.
fn filter() -> Result<Value, Box<dyn Error>> {
    let mut cases = vec![];

    let Named { base, queries, .. } = datasets::clustered();
    println!("clustered: building");
    let index = build(&base, &random_attributes(base.len()), Config::default());
    for percent in [0.1, 1.0, 5.0, 10.0, 25.0, 50.0, 90.0] {
        let last = (percent / 100.0 * ATTRIBUTES as f64) as u32 - 1;
        cases.push(filter_case("random", "clustered", percent, &index, &queries, 0..=last));
    }
    drop(index);

    // The attribute is the cluster, so the matches are together and usually far from the query.
    println!("clustered, attribute = cluster: building");
    let index = build(&base, &base.clusters, Config::default());
    for percent in [1.0, 10.0, 50.0] {
        let last = (percent / 100.0 * 1000.0) as u32 - 1;
        cases.push(filter_case("cluster", "clustered", percent, &index, &queries, 0..=last));
    }
    drop(index);

    println!("fashion-mnist, attribute = label: building");
    let Named { base, queries, .. } = datasets::fashion()?;
    let index = build(&base, &base.clusters, Config::default());
    for (percent, last) in [(10.0, 0), (50.0, 4)] {
        cases.push(filter_case("label", "fashion-mnist", percent, &index, &queries, 0..=last));
    }
    Ok(json!({ "cases": cases }))
}

fn filter_case(
    attribute: &str,
    set: &str,
    percent: f64,
    index: &Index,
    queries: &Dataset,
    range: std::ops::RangeInclusive<u32>,
) -> Value {
    let matches = (0..index.len() as u32).filter(|id| range.contains(&index.attribute(*id))).count();
    let filter: Filter = Some(range);
    // A graph search for one match in a thousand takes many milliseconds.
    let queries = first(queries, if percent < 1.0 { 50 } else { 300 });
    let right = truth(index, &queries, &filter);
    let mut strategies = json!({
        "exact": [measure(index, &queries, &right, 0, &filter, Strategy::Exact)],
    });
    for (name, strategy) in GRAPH_STRATEGIES.into_iter().chain([("auto", Strategy::Auto)]) {
        let points: Vec<Value> = [16, 32, 64, 128, 256]
            .into_iter()
            .map(|ef| measure(index, &queries, &right, ef, &filter, strategy))
            .collect();
        println!("  {set} {attribute} {percent}% {name}: {} at {} us", points[2]["recall"], points[2]["mean_us"]);
        strategies[name] = json!(points);
    }
    json!({
        "set": set, "attribute": attribute, "percent": percent, "matches": matches,
        "queries": queries.len(), "strategies": strategies,
    })
}

fn first(data: &Dataset, count: usize) -> Dataset {
    Dataset { dim: data.dim, vectors: data.vectors[..count * data.dim].to_vec(), clusters: vec![0; count] }
}

/// The same measurement on data of its own, to choose the rule of `Auto`. The filter results are
/// then not measured on the data that the rule was made for.
fn tune() -> Value {
    let (count, dim, seed) = (50_000, 32, 77);
    let shape = Shape::Clustered { clusters: 500 };
    let base = generate(shape, count, dim, seed, 0);
    let queries = generate(shape, 1000, dim, seed, 1);
    let index = build(&base, &random_attributes(count), Config::default());
    let cases: Vec<Value> = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0]
        .into_iter()
        .map(|percent| {
            let last = (percent / 100.0 * ATTRIBUTES as f64) as u32 - 1;
            filter_case("random", "clustered", percent, &index, &queries, 0..=last)
        })
        .collect();
    json!({ "vectors": count, "dim": dim, "seed": seed, "cases": cases })
}

/// The same effort on data with more and more dimensions.
fn dimensions() -> Value {
    let mut rows = vec![];
    for (name, shape) in [("uniform", Shape::Uniform), ("clustered", Shape::Clustered { clusters: 200 })] {
        for dim in [2, 4, 8, 16, 32, 64, 128, 256] {
            let base = generate(shape, 20_000, dim, SEED, 0);
            let queries = generate(shape, 1000, dim, SEED, 1);
            let index = build(&base, &vec![0; base.len()], Config::default());
            let right = truth(&index, &queries, &None);
            let mut row = measure(&index, &queries, &right, 32, &None, Strategy::Through);
            row["shape"] = json!(name);
            row["dim"] = json!(dim);
            println!("{name} {dim}: recall {} distances {}", row["recall"], row["distances"]);
            rows.push(row);
        }
    }
    json!({ "vectors": 20_000, "rows": rows })
}

/// What the neighbour selection heuristic is worth.
fn selection() -> Value {
    let mut rows = vec![];
    for Named { name, base, queries, .. } in [datasets::clustered(), datasets::uniform()] {
        for (label, selection) in [("diverse", Selection::Diverse), ("closest", Selection::Closest)] {
            let config = Config { selection, ..Config::default() };
            let (index, build) = timed_build(&base, &vec![0; base.len()], config);
            let right = truth(&index, &queries, &None);
            let points: Vec<Value> = [20, 80, 320]
                .into_iter()
                .map(|ef| measure(&index, &queries, &right, ef, &None, Strategy::Through))
                .collect();
            println!("{name} {label}: {} unreachable {}", points[1]["recall"], build["unreachable_nodes"]);
            rows.push(json!({ "set": name, "selection": label, "build": build, "points": points }));
        }
    }
    json!({ "rows": rows })
}

/// Many threads read one index at the same time.
fn threads() -> Value {
    let Named { base, queries, .. } = datasets::clustered();
    let index = build(&base, &vec![0; base.len()], Config::default());
    let rounds = 20;
    let mut rows = vec![];
    for threads in [1, 2, 4, 8] {
        let mut rates: Vec<f64> = (0..3)
            .map(|_| {
                let start = Instant::now();
                std::thread::scope(|scope| {
                    for _ in 0..threads {
                        scope.spawn(|| search_all(&index, &queries, rounds));
                    }
                });
                (threads * rounds * queries.len()) as f64 / start.elapsed().as_secs_f64()
            })
            .collect();
        rates.sort_by(f64::total_cmp);
        let row = json!({
            "threads": threads, "qps": rates[1].round(), "qps_low": rates[0].round(), "qps_high": rates[2].round(),
        });
        println!("{row}");
        rows.push(row);
    }
    json!({ "set": "clustered", "ef": 80, "rows": rows })
}

fn search_all(index: &Index, queries: &Dataset, rounds: usize) {
    let mut searcher = index.searcher();
    for _ in 0..rounds {
        for i in 0..queries.len() {
            std::hint::black_box(searcher.search(&Query::new(queries.vector(i), K).effort(80)).unwrap());
        }
    }
}
