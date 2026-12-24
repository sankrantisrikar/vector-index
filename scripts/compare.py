"""Measure hnswlib and FAISS on the vectors that `vindex bench recall` exported.

Same data, same M, construction effort, search effort and k, one thread. Two times are taken,
because each call from Python costs a few microseconds: a batch of all queries for the
throughput, which hides that cost, and single calls for the percentiles, which include it.

hnswlib 0.8.0 has SIMD code for x86 only. Its plain loop is vectorized on ARM only with
-ffast-math, which its build does not set. `make compare` therefore builds it with that flag, so
that the comparison is with the faster version. With --stock, this script measures the normal
build and writes a second file.
"""
from __future__ import annotations

import json
import os
import platform
import statistics
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

import faiss
import hnswlib
import numpy as np

ROOT = Path(__file__).resolve().parent.parent
DATA, RESULTS = ROOT / "data" / "export", ROOT / "results"
M, EF_CONSTRUCTION, K, REPEATS = 16, 200, 10, 3


def load(name: str, dim: int) -> tuple[np.ndarray, np.ndarray]:
    parts = [np.fromfile(DATA / f"{name}.{part}.f32", dtype="<f4").reshape(-1, dim) for part in ("base", "queries")]
    return parts[0], parts[1]


def last_right_distances(base: np.ndarray, queries: np.ndarray) -> np.ndarray:
    """The squared distance of the tenth right answer, by an exact FAISS search."""
    exact = faiss.IndexFlatL2(base.shape[1])
    exact.add(base)
    return exact.search(queries, K)[0][:, -1]


def recall(base: np.ndarray, queries: np.ndarray, ids: np.ndarray, last: np.ndarray) -> float:
    """Distances are computed again here, so that both libraries are judged by the same rule."""
    distances = ((base[ids] - queries[:, None, :]) ** 2).sum(axis=2)
    return float((distances <= last[:, None] * (1 + 1e-5)).mean())


def measure(search, queries: np.ndarray, judge) -> dict:
    ids = search(queries)
    rates, times = [], []
    for _ in range(REPEATS):
        begin = time.perf_counter()
        search(queries)
        rates.append(len(queries) / (time.perf_counter() - begin))
        for i in range(len(queries)):
            one = queries[i:i + 1]
            begin = time.perf_counter()
            search(one)
            times.append((time.perf_counter() - begin) * 1e6)
    p50, p95, p99 = np.percentile(times, [50, 95, 99])
    return {"recall": round(judge(ids), 4), "qps": round(statistics.median(rates)), "qps_low": round(min(rates)),
            "qps_high": round(max(rates)), "p50_us": round(p50, 1), "p95_us": round(p95, 1), "p99_us": round(p99, 1)}


def file_mb(save) -> float:
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "index")
        save(path)
        return round(os.path.getsize(path) / 1e6, 1)


def build_hnswlib(base: np.ndarray):
    index = hnswlib.Index(space="l2", dim=base.shape[1])
    index.init_index(max_elements=len(base), M=M, ef_construction=EF_CONSTRUCTION, random_seed=1)
    index.set_num_threads(1)
    index.add_items(base, num_threads=1)
    return index, index.set_ef, lambda q: index.knn_query(q, k=K, num_threads=1)[0].astype(np.int64), index.save_index


def build_faiss(base: np.ndarray):
    index = faiss.IndexHNSWFlat(base.shape[1], M)
    index.hnsw.efConstruction = EF_CONSTRUCTION
    index.add(base)

    def set_ef(ef: int) -> None:
        index.hnsw.efSearch = ef
    return index, set_ef, lambda q: index.search(q, K)[1], lambda path: faiss.write_index(index, path)


def main() -> None:
    stock = "--stock" in sys.argv
    builders = {"hnswlib": build_hnswlib} if stock else {"hnswlib": build_hnswlib, "faiss": build_faiss}
    faiss.omp_set_num_threads(1)
    ours = json.loads((RESULTS / "recall.json").read_text())
    load_average = os.getloadavg()
    sets = []
    for entry in ours["sets"]:
        base, queries = load(entry["name"], entry["dim"])
        last = last_right_distances(base, queries)
        libraries = {}
        for name, build in builders.items():
            begin = time.perf_counter()
            _index, set_ef, search, save = build(base)
            seconds = time.perf_counter() - begin
            points = []
            for ef in [point["ef"] for point in entry["points"]]:
                set_ef(ef)
                points.append({"ef": ef, **measure(search, queries, lambda ids: recall(base, queries, ids, last))})
                print(entry["name"], name, ef, points[-1]["recall"], points[-1]["qps"], flush=True)
            libraries[name] = {"build_seconds": round(seconds, 2), "file_mb": file_mb(save), "points": points}
        flat = faiss.IndexFlatL2(entry["dim"])
        flat.add(base)
        exact = measure(lambda q: flat.search(q, K)[1], queries, lambda ids: recall(base, queries, ids, last))
        sets.append({"name": entry["name"], "libraries": libraries, "faiss_exact": exact})
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout
    result = {
        "m": M, "ef_construction": EF_CONSTRUCTION, "k": K, "threads": 1, "sets": sets,
        "environment": {
            "date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"), "commit": commit.strip(),
            "system": platform.platform(), "python": platform.python_version(), "hnswlib": "0.8.0",
            "hnswlib_build": "as published" if stock else "with -ffast-math",
            "faiss": faiss.__version__, "faiss_instructions": faiss.get_compile_options().strip(),
            "numpy": np.__version__, "load_average_at_start": [round(x, 2) for x in load_average],
        },
    }
    path = RESULTS / ("compare_stock_hnswlib.json" if stock else "compare.json")
    path.write_text(json.dumps(result, indent=2) + "\n")
    print(f"wrote {path}")


if __name__ == "__main__":
    main()
