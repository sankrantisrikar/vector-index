# vector-index

A search engine for "find the most similar items". It compares a query with a small part of the data instead of all of it, and it reports how often that misses a right answer. The index (HNSW) is written from scratch in Rust, without unsafe code and without dependencies.

[![ci](https://github.com/sankrantisrikar/vector-index/actions/workflows/ci.yml/badge.svg)](https://github.com/sankrantisrikar/vector-index/actions/workflows/ci.yml)

![A search goes down through three layers, misses the right answers, and finds them with more effort](docs/media/demo.gif)

This is a recording of the demo running locally ([video](docs/media/demo.mp4)). You can also [use it in your browser](https://sankrantisrikar.github.io/vector-index/demo/). That page is live: the Rust index runs in it as WebAssembly. Only the benchmark charts are recorded.

```bash
git clone https://github.com/sankrantisrikar/vector-index.git
cd vector-index
make demo
```

Needs Rust 1.88 or newer. No account, no key, no other service. Tested on macOS (Apple M4). All tests also passed in a Linux container (arm64, 2 CPUs).

## The problem

Search, recommendations and retrieval for language models turn items into lists of numbers (vectors) and look for the closest ones. Comparing a query with every vector is always right, but the time grows with the data. An approximate index is much faster and sometimes wrong. The useful questions are how often it is wrong, what that costs, and when it stops working.

## How it works

```mermaid
flowchart TD
    query["Query: vector, k, effort, filter"] --> few{"Do few vectors match the filter?"}
    few -->|yes| scan["Exact scan of the matches"]
    few -->|no| top["Top layer: few nodes, long links"]
    top -->|"closest node"| middle["Middle layers"]
    middle -->|"closest node"| ground["Ground layer: all vectors.<br>Keep the ef best, stop when nothing closer waits"]
    ground --> answer["The k closest that match"]
    scan --> answer
```

- Every vector is a node with links to some neighbours. About one in 16 is also on the next layer, so the upper layers have long links that cover distance quickly.
- **The number that controls everything is the effort (`ef`):** how many of the best nodes the search keeps while it walks. More effort, more comparisons, fewer misses.
- A new node does not simply link to its closest neighbours. It skips a neighbour that an existing link already leads to, so some links leave the cluster.
- A filter has an exact meaning: the k closest vectors **among those that match**. [Five strategies](docs/decisions.md#filtered-search-the-exact-meaning) are implemented and compared.
- An index can be saved and loaded. The file has a version and a checksum, and damaged files are refused.

The algorithm is from Malkov and Yashunin, [arXiv 1603.09320](https://arxiv.org/abs/1603.09320).

## Results

One thread on an Apple M4, effort 80, 1,000 queries that are not in the index. hnswlib and FAISS ran with equal parameters. The machine was shared with other work, so the times have some noise.

<!-- table summary -->
| Data | Recall@10 | Queries/s | p95 | p99 | Exact scan, queries/s | hnswlib: recall, queries/s | FAISS: recall, queries/s |
|---|---:|---:|---:|---:|---:|---:|---:|
| clustered, 100,000 × 64 | 100.0% | 39,030 | 32 µs | 37 µs | 1,833 | 100.0%, 35,923 | 100.0%, 24,341 |
| uniform, 100,000 × 64 | 62.1% | 13,829 | 103 µs | 143 µs | 1,739 | 61.7%, 14,148 | 62.5%, 16,204 |
| fashion-mnist, 60,000 × 784 | 99.8% | 5,424 | 250 µs | 285 µs | 320 | 99.8%, 4,882 | 99.8%, 6,829 |
<!-- end -->

- On the two sets with structure, it finds over 99% of the right answers and is 17 to 21 times as fast as our own exact scan.
- **On uniform noise it finds only 62%.** This is expected, and both libraries do the same.
- Recall is equal to hnswlib's within half a point, which is good evidence that the algorithm is right. The speed is in the same range as both libraries **on this ARM processor**. hnswlib has its prefetching and hand-written SIMD only for x86, so expect to lose there. It was built with an extra flag to make it faster; as published it is slower.
- An exact scan is not always the slow choice. FAISS answers all 1,000 image queries in one batch with a matrix multiplication, at about twice the speed of this index at effort 80 and without a miss.

**With a filter**, the average time at the lowest effort that finds 95% of the right answers:

<!-- table filter -->
| Data, attribute | Match | Exact scan | Filter afterwards | Walk through all | Walk on matches | Automatic |
|---|---:|---:|---:|---:|---:|---:|
| clustered, random | 0.1% | 1 µs (scan) | 13,099 µs (ef 16) | 5,238 µs (ef 16) | only 1.6% | 1 µs (scan) |
| clustered, random | 1.0% | 9 µs (scan) | 1,497 µs (ef 16) | 857 µs (ef 16) | only 69.7% | 9 µs (scan) |
| clustered, random | 5.0% | 41 µs (scan) | 205 µs (ef 16) | 182 µs (ef 16) | 142 µs (ef 64) | 42 µs (scan) |
| clustered, random | 10.0% | 83 µs (scan) | 97 µs (ef 16) | 65 µs (ef 16) | 45 µs (ef 16) | 69 µs (ef 16) |
| clustered, random | 25.0% | 297 µs (scan) | 41 µs (ef 16) | 25 µs (ef 16) | 51 µs (ef 16) | 46 µs (ef 16) |
| clustered, random | 50.0% | 892 µs (scan) | 19 µs (ef 16) | 16 µs (ef 16) | 27 µs (ef 16) | 16 µs (ef 16) |
| clustered, random | 90.0% | 2,133 µs (scan) | 10 µs (ef 16) | 10 µs (ef 16) | 14 µs (ef 16) | 13 µs (ef 16) |
| clustered, cluster | 1.0% | 10 µs (scan) | 4,138 µs (ef 16) | 1,304 µs (ef 16) | only 73.7% | 11 µs (scan) |
| clustered, cluster | 10.0% | 80 µs (scan) | 365 µs (ef 16) | 265 µs (ef 32) | 41 µs (ef 32) | 224 µs (ef 32) |
| clustered, cluster | 50.0% | 674 µs (scan) | 60 µs (ef 16) | 30 µs (ef 16) | 45 µs (ef 32) | 28 µs (ef 16) |
| fashion-mnist, label | 10.0% | 1,168 µs (scan) | 6,663 µs (ef 16) | 2,480 µs (ef 16) | only 44.0% | 2,478 µs (ef 16) |
| fashion-mnist, label | 50.0% | 8,026 µs (scan) | 3,252 µs (ef 16) | 1,152 µs (ef 16) | only 73.2% | 1,186 µs (ef 16) |
<!-- end -->

"only" means that no effort up to 256 reached 95%. "random" attributes are spread evenly, "cluster" and "label" attributes belong to similar vectors.

- **A scan** wins when few vectors match, up to 5% to 8% here, and also at 10% on the images.
- **Walking through all** wins when many match. It never got stuck in these runs.
- **Walking only on matches** wins around 10% on the clustered data, and it fails when matches are too few or far away.
- **Filtering afterwards** never clearly wins at equal recall. It comes close when 90% match, and it is the simplest to add to an existing index.

All tables, the method and the reasons are in [docs/benchmarks.md](docs/benchmarks.md).

## What was tested

47 automated tests, including these attempts to break it:

| Attempt | Result |
|---|---|
| Change every byte of a saved index, three ways each | Refused every time |
| Cut the file at every possible length | Refused every time |
| Change random bytes and repair the checksum, 20,000 times | Refused, or loaded and searched without a panic |
| Insert or search NaN, infinity and huge values | Error, and the index is unchanged |
| Insert 1,000 copies of one vector | All found, and no other vector becomes unreachable |
| Build with ten different seeds | Recall stays above a fixed limit for each |
| Search from eight threads at once | Same answers as from one |
| Save halfway, load and continue | Byte-for-byte the same as without the break |
| Run in the browser and natively | Same graphs and same answers |
| Put 16 deliberate bugs into the code | The tests catch all 16 ([list](results/mutation.json)) |

## Design trade-offs

| Choice | Gains | Costs |
|---|---|---|
| No unsafe code | No memory errors, easy to read | No prefetching and no hand-written SIMD. FAISS is faster on the images |
| Links in one flat array | One memory block per visited node | Unused space when a node has few links |
| Search shares the index, insert owns it | The compiler rules out data races | No search during an insert |
| Exact copies share one node | Copies cannot fill the link lists | A lookup per result when copies exist |
| A cost rule picks scan or graph | Selective filters are exact and fast | Wrong when the matches are far from the query |

## Limitations

- No deletes and no updates. To remove a vector, build a new index.
- The build uses one thread, and everything must fit in memory.
- The automatic choice assumes that matching vectors are spread evenly. On Fashion-MNIST with a label as the filter and an effort of 16, it picks the graph although a scan is about twice as fast.
- Uniform noise in many dimensions defeats the index. This is a property of the data, and more effort only helps slowly.
- The largest test had 100,000 vectors. Nothing is known about a million.
- Not verified: speed on x86, Windows, and searches while the machine is short of memory.

## Commands

| Command | What it runs |
|---|---|
| `make demo` | The page on a free local port |
| `make test` | Rust tests and browser tests (needs Python 3) |
| `make mutation` | The deliberate bugs |
| `make bench` | All measurements, about 15 minutes. Downloads Fashion-MNIST (30 MB) |
| `make report` | Copies the numbers from `results/` into the documents |
| `make lint` | Formatting, Clippy, Ruff, and a check that the documents match the results |
| `make wasm` | Builds the index for the page |
| `make record` | Records the demo again |

| Folder | Content |
|---|---|
| `src/` | The index. Start with `insert.rs`, `select.rs` and `search.rs` |
| `wasm/`, `docs/demo/` | The browser version and the page |
| `cli/` | Benchmarks, report and local web server |
| `docs/` | [Decisions](docs/decisions.md), [benchmarks](docs/benchmarks.md), [interview notes](docs/interview.md) |

## Credits and license

Built by Srikar Sankranti with substantial help from Claude, Anthropic's AI model, which wrote much of the code, tests and documentation under my direction.

[Fashion-MNIST](https://github.com/zalandoresearch/fashion-mnist) is from Zalando Research under the MIT licence. It is downloaded for the benchmark and not part of this repository. The code is under the [MIT License](LICENSE).
