//! Truth, recall and time.

use std::hint::black_box;
use std::ops::RangeInclusive;
use std::process::Command;
use std::thread;
use std::time::Instant;

use serde_json::{Value, json};
use vector_index::data::Dataset;
use vector_index::{Index, Near, Query, Strategy};

pub const K: usize = 10;
pub const REPEATS: usize = 3;

pub type Filter = Option<RangeInclusive<u32>>;

/// The right answers, from an exact scan on four threads. The tests compare this scan with a
/// plain sort.
pub fn truth(index: &Index, queries: &Dataset, filter: &Filter) -> Vec<Vec<Near>> {
    let numbers: Vec<usize> = (0..queries.len()).collect();
    let answer = |part: &[usize]| -> Vec<Vec<Near>> {
        let mut searcher = index.searcher();
        part.iter().map(|i| searcher.search(&query(queries, *i, 0, filter, Strategy::Exact)).unwrap()).collect()
    };
    thread::scope(|scope| {
        let parts: Vec<_> =
            numbers.chunks(queries.len().div_ceil(4)).map(|part| scope.spawn(|| answer(part))).collect();
        parts.into_iter().flat_map(|part| part.join().unwrap()).collect()
    })
}

fn query<'a>(queries: &'a Dataset, i: usize, ef: usize, filter: &Filter, strategy: Strategy) -> Query<'a> {
    Query { filter: filter.clone(), ..Query::new(queries.vector(i), K).effort(ef).strategy(strategy) }
}

/// Runs all queries once to warm up and then `REPEATS` times, on one thread.
pub fn measure(
    index: &Index,
    queries: &Dataset,
    truth: &[Vec<Near>],
    ef: usize,
    filter: &Filter,
    strategy: Strategy,
) -> Value {
    let mut searcher = index.searcher();
    let (mut recalls, mut distances, mut exact) = (vec![], 0, 0);
    for (i, truth) in truth.iter().enumerate() {
        let answer = searcher.search(&query(queries, i, ef, filter, strategy)).unwrap();
        recalls.push(recall(&answer, truth));
        distances += searcher.work().distances;
        exact += usize::from(searcher.work().exact);
    }
    let (mut times, mut rates) = (vec![], vec![]);
    for _ in 0..REPEATS {
        let start = Instant::now();
        for i in 0..queries.len() {
            let query = query(queries, i, ef, filter, strategy);
            let begin = Instant::now();
            black_box(searcher.search(&query).unwrap());
            times.push(begin.elapsed().as_nanos() as f64 / 1000.0);
        }
        rates.push(queries.len() as f64 / start.elapsed().as_secs_f64());
    }
    times.sort_by(f64::total_cmp);
    rates.sort_by(f64::total_cmp);
    let (mean, margin) = mean_and_margin(&recalls);
    json!({
        "ef": ef,
        "recall": round(mean, 4),
        "recall_margin": round(margin, 4),
        "qps": rates[REPEATS / 2].round(),
        "qps_low": rates[0].round(),
        "qps_high": rates[REPEATS - 1].round(),
        "mean_us": round(times.iter().sum::<f64>() / times.len() as f64, 1),
        "p50_us": round(percentile(&times, 0.50), 1),
        "p95_us": round(percentile(&times, 0.95), 1),
        "p99_us": round(percentile(&times, 0.99), 1),
        "distances": (distances as f64 / queries.len() as f64).round(),
        "scanned": round(exact as f64 / queries.len() as f64, 3),
    })
}

/// An answer counts as right if it is not farther than the last right one, so that equal
/// distances do not count as a mistake.
fn recall(answer: &[Near], truth: &[Near]) -> f64 {
    match truth.last() {
        Some(last) => answer.iter().filter(|near| near.distance <= last.distance).count() as f64 / truth.len() as f64,
        None => 1.0,
    }
}

/// The mean and half the width of its 95% confidence interval, over queries.
fn mean_and_margin(values: &[f64]) -> (f64, f64) {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let variance = values.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (mean, 1.96 * (variance / n).sqrt())
}

fn percentile(sorted: &[f64], share: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * share).round() as usize]
}

pub fn round(value: f64, digits: i32) -> f64 {
    let scale = 10f64.powi(digits);
    (value * scale).round() / scale
}

/// What a reader needs to judge the numbers.
pub fn environment() -> Value {
    let cpu = if cfg!(target_os = "macos") {
        output("sysctl", &["-n", "machdep.cpu.brand_string"])
    } else {
        output("sh", &["-c", "grep -m1 'model name' /proc/cpuinfo | cut -d: -f2"])
    };
    json!({
        "date": output("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]),
        "commit": output("git", &["rev-parse", "--short", "HEAD"]),
        "uncommitted_code": !output("git", &["status", "--porcelain", "--", "src", "cli", "Cargo.lock"]).is_empty(),
        "cpu": cpu,
        "system": output("uname", &["-srm"]),
        "rust": output("rustc", &["--version"]),
        "load_average_at_start": output("uptime", &[]).rsplit(':').next().unwrap_or("").trim(),
        "queries_per_point": 1000,
        "repeats": REPEATS,
        "k": K,
    })
}

fn output(program: &str, arguments: &[&str]) -> String {
    match Command::new(program).args(arguments).output() {
        Ok(output) => String::from_utf8_lossy(&output.stdout).trim().to_string(),
        Err(_) => "unknown".into(),
    }
}
