//! Copies the numbers in `results/` into the documents and the demo page, so that no number is
//! typed by hand. A table goes between `<!-- table NAME -->` and `<!-- end -->`.

use std::error::Error;
use std::fs;

use serde_json::Value;

const DOCUMENTS: [&str; 2] = ["README.md", "docs/benchmarks.md"];
/// The result files that the page draws.
const PAGE_DATA: [&str; 3] = ["recall", "compare", "dimensions"];
/// A filtered search is compared at the lowest effort that reaches this recall.
const GOAL: f64 = 0.95;

pub fn run(check: bool) -> Result<(), Box<dyn Error>> {
    let mut old = vec![];
    for path in DOCUMENTS {
        let text = fs::read_to_string(path)?;
        update(path, &fill(&text)?, &text, check, &mut old)?;
    }
    for name in PAGE_DATA {
        let path = format!("docs/demo/results/{name}.json");
        let current = fs::read_to_string(&path).unwrap_or_default();
        update(&path, &fs::read_to_string(format!("results/{name}.json"))?, &current, check, &mut old)?;
    }
    if old.is_empty() { Ok(()) } else { Err(format!("run `make report`, these are out of date: {old:?}").into()) }
}

fn update(path: &str, new: &str, current: &str, check: bool, old: &mut Vec<String>) -> std::io::Result<()> {
    if new == current {
        return Ok(());
    }
    if check {
        old.push(path.into());
        return Ok(());
    }
    fs::write(path, new)
}

fn fill(text: &str) -> Result<String, Box<dyn Error>> {
    let (start, end) = ("<!-- table ", "<!-- end -->");
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(start) {
        let (before, marked) = rest.split_at(at);
        let line_end = marked.find("-->").ok_or("a table marker is not closed")? + 3;
        let name = marked[start.len()..line_end - 3].trim();
        let after = marked.find(end).ok_or_else(|| format!("table {name} has no end"))?;
        out += before;
        out += &marked[..line_end];
        out += &format!("\n{}\n", table(name)?);
        rest = &marked[after..];
    }
    Ok(out + rest)
}

fn read(name: &str) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&fs::read_to_string(format!("results/{name}.json"))?)?)
}

fn table(name: &str) -> Result<String, Box<dyn Error>> {
    let rows = match name {
        "summary" => summary(&read("recall")?, &read("compare")?),
        "build" => build(&read("recall")?, &read("compare")?),
        "filter" => filter(&read("filter")?),
        "tune" => filter(&read("tune")?),
        "dimensions" => dimensions(&read("dimensions")?),
        "selection" => selection(&read("selection")?),
        "libraries" => libraries(&read("recall")?, &read("compare")?, &read("compare_stock_hnswlib")?),
        "threads" => threads(&read("threads")?),
        "environment" => environment()?,
        other => match other.strip_prefix("recall ") {
            Some(set) => recall(set, &read("recall")?, &read("compare")?),
            None => return Err(format!("there is no table {other}").into()),
        },
    };
    Ok(markdown(&rows))
}

fn markdown(rows: &[Vec<String>]) -> String {
    let line = |row: &Vec<String>| format!("| {} |", row.join(" | "));
    let rule = format!("|---|{}", "---:|".repeat(rows[0].len() - 1));
    let mut lines = vec![line(&rows[0]), rule];
    lines.extend(rows[1..].iter().map(line));
    lines.join("\n")
}

fn header(names: &[&str]) -> Vec<Vec<String>> {
    vec![names.iter().map(|name| name.to_string()).collect()]
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn float(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

/// 12345 -> 12,345
fn whole(value: &Value) -> String {
    let digits = format!("{:.0}", float(value));
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn percent(value: &Value) -> String {
    format!("{:.1}%", 100.0 * float(value))
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("?").to_string()
}

fn at_effort(points: &Value, ef: u64) -> &Value {
    list(points).iter().find(|point| point["ef"] == ef).unwrap_or(&Value::Null)
}

fn library<'a>(compare: &'a Value, set: &Value, name: &str) -> &'a Value {
    let found = list(&compare["sets"]).iter().find(|other| other["name"] == set["name"]);
    found.map_or(&Value::Null, |other| &other["libraries"][name])
}

fn summary(recall: &Value, compare: &Value) -> Vec<Vec<String>> {
    let mut rows = header(&[
        "Data",
        "Recall@10",
        "Queries/s",
        "p95",
        "p99",
        "Exact scan, queries/s",
        "hnswlib: recall, queries/s",
        "FAISS: recall, queries/s",
    ]);
    for set in list(&recall["sets"]) {
        let point = at_effort(&set["points"], 80);
        let other = |name| {
            let point = at_effort(&library(compare, set, name)["points"], 80);
            format!("{}, {}", percent(&point["recall"]), whole(&point["qps"]))
        };
        rows.push(vec![
            format!("{}, {} × {}", text(&set["name"]), whole(&set["vectors"]), set["dim"]),
            percent(&point["recall"]),
            whole(&point["qps"]),
            format!("{} µs", whole(&point["p95_us"])),
            format!("{} µs", whole(&point["p99_us"])),
            whole(&set["exact"]["qps"]),
            other("hnswlib"),
            other("faiss"),
        ]);
    }
    rows
}

/// Queries per second at effort 80, with both builds of hnswlib and FAISS's exact scan.
fn libraries(recall: &Value, compare: &Value, stock: &Value) -> Vec<Vec<String>> {
    let mut rows = header(&[
        "Queries/s, ef 80",
        "This index",
        "hnswlib, vectorized",
        "hnswlib, as published",
        "FAISS",
        "FAISS exact scan, batch",
    ]);
    for (set, exact) in list(&recall["sets"]).iter().zip(list(&compare["sets"])) {
        let speed = |file, name| whole(&at_effort(&library(file, set, name)["points"], 80)["qps"]);
        rows.push(vec![
            text(&set["name"]),
            whole(&at_effort(&set["points"], 80)["qps"]),
            speed(compare, "hnswlib"),
            speed(stock, "hnswlib"),
            speed(compare, "faiss"),
            whole(&exact["faiss_exact"]["qps"]),
        ]);
    }
    rows
}

fn recall(name: &str, recall: &Value, compare: &Value) -> Vec<Vec<String>> {
    let mut rows = header(&[
        "ef",
        "Recall@10 (±95%)",
        "Queries/s (low to high)",
        "p50 µs",
        "p95 µs",
        "p99 µs",
        "Compared",
        "hnswlib recall",
        "Queries/s",
        "p99 µs",
        "FAISS recall",
        "Queries/s",
        "p99 µs",
    ]);
    let Some(set) = list(&recall["sets"]).iter().find(|set| set["name"] == name) else { return rows };
    let own = |ef: String, point: &Value| {
        vec![
            ef,
            format!("{} ±{:.1}", percent(&point["recall"]), 100.0 * float(&point["recall_margin"])),
            format!("{} ({} to {})", whole(&point["qps"]), whole(&point["qps_low"]), whole(&point["qps_high"])),
            whole(&point["p50_us"]),
            whole(&point["p95_us"]),
            whole(&point["p99_us"]),
            whole(&point["distances"]),
        ]
    };
    for point in list(&set["points"]) {
        let mut row = own(point["ef"].to_string(), point);
        for name in ["hnswlib", "faiss"] {
            let other = at_effort(&library(compare, set, name)["points"], point["ef"].as_u64().unwrap_or(0));
            row.extend([percent(&other["recall"]), whole(&other["qps"]), whole(&other["p99_us"])]);
        }
        rows.push(row);
    }
    let mut row = own("exact scan".into(), &set["exact"]);
    row.extend(["", "", ""].map(String::from));
    let flat = list(&compare["sets"]).iter().find(|other| other["name"] == name).map(|other| &other["faiss_exact"]);
    let flat = flat.unwrap_or(&Value::Null);
    row.extend([percent(&flat["recall"]), whole(&flat["qps"]), whole(&flat["p99_us"])]);
    rows.push(row);
    rows
}

fn build(recall: &Value, compare: &Value) -> Vec<Vec<String>> {
    let mut rows = header(&[
        "Data",
        "Build",
        "hnswlib build",
        "FAISS build",
        "Vectors",
        "Links",
        "Saved file",
        "hnswlib file",
        "FAISS file",
        "Unreachable nodes",
    ]);
    for set in list(&recall["sets"]) {
        let own = &set["build"];
        let seconds = |value: &Value| format!("{:.1} s", float(value));
        let size = |value: &Value| format!("{:.0} MB", float(value));
        let (hnswlib, faiss) = (library(compare, set, "hnswlib"), library(compare, set, "faiss"));
        rows.push(vec![
            text(&set["name"]),
            seconds(&own["build_seconds"]),
            seconds(&hnswlib["build_seconds"]),
            seconds(&faiss["build_seconds"]),
            size(&own["vector_mb"]),
            size(&own["link_mb"]),
            size(&own["file_mb"]),
            size(&hnswlib["file_mb"]),
            size(&faiss["file_mb"]),
            whole(&own["unreachable_nodes"]),
        ]);
    }
    rows
}

fn filter(result: &Value) -> Vec<Vec<String>> {
    let mut rows = header(&[
        "Data, attribute",
        "Match",
        "Exact scan",
        "Filter afterwards",
        "Walk through all",
        "Walk on matches",
        "Automatic",
    ]);
    for case in list(&result["cases"]) {
        let mut row =
            vec![format!("{}, {}", text(&case["set"]), text(&case["attribute"])), format!("{}%", case["percent"])];
        for name in ["exact", "post", "through", "two-hop", "auto"] {
            row.push(cheapest(list(&case["strategies"][name]), name == "exact"));
        }
        rows.push(row);
    }
    rows
}

/// The time at the lowest effort that reaches the goal, or the best recall if none does.
fn cheapest(points: &[Value], exact: bool) -> String {
    if let Some(point) = points.iter().find(|point| float(&point["recall"]) >= GOAL) {
        let effort =
            if exact || float(&point["scanned"]) == 1.0 { "scan".into() } else { format!("ef {}", point["ef"]) };
        return format!("{} µs ({effort})", whole(&point["mean_us"]));
    }
    let best = points.iter().max_by(|a, b| float(&a["recall"]).total_cmp(&float(&b["recall"])));
    best.map_or("not measured".into(), |point| format!("only {}", percent(&point["recall"])))
}

fn dimensions(result: &Value) -> Vec<Vec<String>> {
    let mut rows = header(&["Dimensions", "Uniform: recall", "Compared", "Clustered: recall", "Compared"]);
    let all = list(&result["rows"]);
    for uniform in all.iter().filter(|row| row["shape"] == "uniform") {
        let same = |row: &&Value| row["shape"] == "clustered" && row["dim"] == uniform["dim"];
        let clustered = all.iter().find(same).unwrap_or(&Value::Null);
        rows.push(vec![
            uniform["dim"].to_string(),
            percent(&uniform["recall"]),
            whole(&uniform["distances"]),
            percent(&clustered["recall"]),
            whole(&clustered["distances"]),
        ]);
    }
    rows
}

fn selection(result: &Value) -> Vec<Vec<String>> {
    let mut rows =
        header(&["Data", "Links chosen", "Recall, ef 20", "Recall, ef 80", "Recall, ef 320", "Unreachable nodes"]);
    for row in list(&result["rows"]) {
        let mut cells = vec![text(&row["set"]), text(&row["selection"])];
        cells.extend(list(&row["points"]).iter().map(|point| percent(&point["recall"])));
        cells.push(whole(&row["build"]["unreachable_nodes"]));
        rows.push(cells);
    }
    rows
}

fn threads(result: &Value) -> Vec<Vec<String>> {
    let mut rows = header(&["Threads", "Queries/s", "Low to high", "Against one thread"]);
    let one = list(&result["rows"]).first().map_or(f64::NAN, |row| float(&row["qps"]));
    for row in list(&result["rows"]) {
        rows.push(vec![
            row["threads"].to_string(),
            whole(&row["qps"]),
            format!("{} to {}", whole(&row["qps_low"]), whole(&row["qps_high"])),
            format!("{:.1}×", float(&row["qps"]) / one),
        ]);
    }
    rows
}

fn environment() -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut rows = header(&["File", "Date (UTC)", "Commit", "Load average at start", "Uncommitted code"]);
    for name in ["recall", "compare", "compare_stock_hnswlib", "filter", "tune", "dimensions", "selection", "threads"] {
        let environment = &read(name)?["environment"];
        let load = &environment["load_average_at_start"];
        rows.push(vec![
            format!("`results/{name}.json`"),
            text(&environment["date"]),
            text(&environment["commit"]),
            load.as_str()
                .map_or_else(|| list(load).iter().map(Value::to_string).collect::<Vec<_>>().join(" "), String::from),
            environment["uncommitted_code"]
                .as_bool()
                .map_or("not recorded", |dirty| if dirty { "yes" } else { "no" })
                .into(),
        ]);
    }
    Ok(rows)
}
