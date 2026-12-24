# Decisions

Written before the code. Later changes are added below the original text, marked "Changed".

## What is built

An HNSW index (Malkov and Yashunin, "Efficient and robust approximate nearest neighbor search using Hierarchical Navigable Small World graphs", arXiv 1603.09320). Squared Euclidean distance on 32-bit floats. One integer attribute per vector, which a search can filter by range.

Milestones: design, core index with tests, persistence with damage tests, benchmarks and comparison, page, documents.

Out of scope: deletes and updates, compression, other distances, parallel build, an index larger than memory, a network API.

## Filtered search: the exact meaning

A filter is an inclusive range of the attribute. The right answer is: **of the vectors whose attribute is in the range, the k with the smallest distance to the query; equal distances are ordered by id.** If fewer than k vectors match, all of them are the answer. A result never contains a vector that does not match. Approximate strategies may miss some of the right answer; that share is what recall measures.

| Strategy | What it does |
|---|---|
| `Exact` | Compares the query with every matching vector |
| `Post` | Normal search with effort `ef`, then drops what does not match. With fewer than k left, doubles `ef` and starts again |
| `Through` | Walks through all vectors, but only matching ones count as found. It stops when `ef` matching ones are found and nothing closer is waiting |
| `TwoHop` | Compares only matching vectors. When a neighbour does not match, looks at the neighbours of that neighbour instead (the idea of ACORN-1, arXiv 2403.04871) |
| `Auto` | Exact when few vectors match, otherwise a graph strategy. The limit comes from measurements on data that the reported results do not use |

## Choices

1. **No unsafe code in the index.** `#![forbid(unsafe_code)]`. This gives up memory prefetching and hand-written SIMD, which hnswlib and FAISS use. The benchmark shows what that costs.
2. **No dependencies in the index crate.** The random generator and CRC-32 are short and tested against published values.
3. **Levels come from a hash of the seed and the id**, not from a running generator. Nothing extra needs saving, and an index that is saved, loaded and continued is byte-for-byte the same as one built in one go. The chance to go up a level is 1/M, which is the paper's distribution for mL = 1/ln(M), drawn without a logarithm so that every platform gives the same graph.
4. **Exact copies share one node.** If an insert finds a vector at distance zero, the id is added to that node. Otherwise a group of copies larger than the neighbour list fills its own lists and becomes an island.
5. **Neighbour lists sit in one flat array**, a length and then the ids. A search reads one block per visited node.
6. **Reads share, writes exclude.** Search takes `&self`, insert takes `&mut self`. The compiler rejects a search during an insert. Each thread has its own `Searcher` with its own working memory.
7. **Bad input is an error, not a panic.** NaN, infinity and components above 1e15 are rejected. The last one keeps a squared distance finite.
8. **File format: magic, version, header, arrays, CRC-32.** Loading checks the length before it reserves memory, then the checksum, then that every link points to a node that exists. Saving writes a temporary file, syncs it and renames it.
9. **Public data: Fashion-MNIST** (60,000 images of 784 pixels, MIT licence), downloaded by a script with pinned checksums. SIFT1M is the usual choice, but its page states no licence.
10. **The page runs the index itself.** The index compiles to WebAssembly with a small export layer and no binding generator. The page is a static folder, so the local demo and the published page are the same files. Only the benchmark charts are recorded.
11. **Synthetic data without logarithms or cosines.** A normal value is approximated by the sum of 12 uniform values, so all platforms generate the same bits.

## Baselines

Our own exact scan (same distance code, contiguous memory), and hnswlib and FAISS with equal M, construction effort and search effort, one thread each. Expected: both are faster at equal effort, and recall is about equal.

## Changed after the first version

- **`Auto` uses `Through`, not `TwoHop`.** The tuning data showed that `TwoHop` compares few vectors but is not faster in most cases, because it reads the attributes of many nodes. It also gets stuck with few matches. `Through` is slower at worst, but reliable.
- **The limit for a scan is a cost rule**, m² < 28·ef·n, instead of a fixed multiple of `ef`. It comes from `results/tune.json`. It was not adjusted after the filter results showed where it is wrong (matches that are far from the query). A second look at the same results would turn them into tuning data.
- **`Auto` scans if the walk finds fewer than k.** More than k vectors match at that point, so a short answer always means that no path leads to them.
- **hnswlib is built with `-ffast-math`.** As published it has no SIMD on ARM, and beating that would say little.
- **The libraries are judged by our exact distances.** The first version used FAISS's own exact search, which rounds large values and marked some right answers as wrong.
- **Fused multiply-add stays unused.** It is probably faster on ARM, but the browser has no such instruction in its standard set. Equal bits everywhere make the test "browser equals native" possible.
