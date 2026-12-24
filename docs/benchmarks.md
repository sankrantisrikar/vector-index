# Benchmarks

Run `make bench`, then `make report`. All tables here are generated from the files in `results/`, and `make lint` fails if they differ.

## Setup

- Apple M4, 10 cores, 16 GB, macOS. One thread, except where the text says otherwise.
- M = 16, construction effort 200, k = 10, for this index and for both libraries.
- **Other programs were running** (a browser, a video call app, other builds). The load average is in the last table. Compare large differences, not small ones.
- 1,000 queries that are not in the index (300 or 50 with a filter). One round to warm up, then three timed rounds. The rate is the middle round, with the slowest and fastest beside it. Percentiles are over all timed queries.
- Recall@10 is the share of the 10 right answers that the search found. An answer at the same distance as the tenth counts as right. The right answers come from an exact scan. "±" is half the 95% confidence interval over queries.
- The search effort was not tuned for any table. Every measured effort is shown.

| Data | Vectors | Dimensions | Source |
|---|---|---|---|
| clustered | 100,000 | 64 | Synthetic: 1,000 round clusters, seed 2026 (`src/data.rs`) |
| uniform | 100,000 | 64 | Synthetic: independent uniform values, seed 2026 |
| fashion-mnist | 60,000 | 784 | Real images, [MIT licence](https://github.com/zalandoresearch/fashion-mnist). Queries are the first 1,000 test images |

## Recall against speed

### clustered

<!-- table recall clustered -->
| ef | Recall@10 (±95%) | Queries/s (low to high) | p50 µs | p95 µs | p99 µs | Compared | hnswlib recall | Queries/s | p99 µs | FAISS recall | Queries/s | p99 µs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 93.8% ±0.5 | 166,269 (161,094 to 172,390) | 6 | 8 | 10 | 243 | 93.7% | 139,292 | 14 | 93.7% | 100,645 | 22 |
| 20 | 99.1% ±0.2 | 107,954 (105,470 to 110,929) | 9 | 12 | 14 | 311 | 99.1% | 94,327 | 18 | 99.0% | 86,858 | 31 |
| 40 | 100.0% ±0.0 | 62,551 (61,170 to 65,592) | 16 | 20 | 24 | 418 | 100.0% | 58,270 | 27 | 100.0% | 37,500 | 71 |
| 80 | 100.0% ±0.0 | 39,030 (38,308 to 39,101) | 26 | 32 | 37 | 592 | 100.0% | 35,923 | 48 | 100.0% | 24,341 | 139 |
| 160 | 100.0% ±0.0 | 18,109 (17,881 to 18,119) | 55 | 64 | 72 | 1,428 | 100.0% | 15,662 | 106 | 100.0% | 10,881 | 154 |
| 320 | 100.0% ±0.0 | 8,654 (8,417 to 8,672) | 116 | 133 | 143 | 3,114 | 100.0% | 7,223 | 262 | 100.0% | 3,896 | 424 |
| 640 | 100.0% ±0.0 | 4,152 (4,041 to 4,284) | 238 | 274 | 296 | 6,156 | 100.0% | 3,477 | 403 | 100.0% | 1,854 | 712 |
| exact scan | 100.0% ±0.0 | 1,833 (1,832 to 1,836) | 543 | 563 | 576 | 100,000 |  |  |  | 100.0% | 2,573 | 496 |
<!-- end -->

### uniform

<!-- table recall uniform -->
| ef | Recall@10 (±95%) | Queries/s (low to high) | p50 µs | p95 µs | p99 µs | Compared | hnswlib recall | Queries/s | p99 µs | FAISS recall | Queries/s | p99 µs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 17.8% ±0.9 | 82,896 (76,043 to 84,757) | 12 | 18 | 22 | 479 | 18.0% | 91,148 | 19 | 19.1% | 126,898 | 15 |
| 20 | 28.8% ±1.1 | 54,893 (53,650 to 56,445) | 18 | 24 | 27 | 796 | 29.4% | 51,827 | 31 | 31.0% | 65,241 | 25 |
| 40 | 44.8% ±1.1 | 32,440 (29,363 to 33,838) | 31 | 40 | 44 | 1,334 | 44.8% | 28,141 | 52 | 45.7% | 35,135 | 47 |
| 80 | 62.1% ±1.1 | 13,829 (12,239 to 13,969) | 71 | 103 | 143 | 2,290 | 61.7% | 14,148 | 97 | 62.5% | 16,204 | 96 |
| 160 | 78.8% ±0.9 | 7,051 (5,634 to 7,792) | 132 | 195 | 601 | 4,068 | 79.0% | 7,830 | 154 | 79.3% | 8,380 | 187 |
| 320 | 91.3% ±0.6 | 3,734 (3,444 to 4,430) | 245 | 344 | 495 | 7,359 | 91.4% | 4,030 | 327 | 91.0% | 3,637 | 523 |
| 640 | 97.3% ±0.3 | 1,963 (1,768 to 2,015) | 495 | 680 | 978 | 13,044 | 97.4% | 2,072 | 585 | 96.7% | 1,509 | 1,706 |
| exact scan | 100.0% ±0.0 | 1,739 (1,737 to 1,830) | 550 | 653 | 790 | 100,000 |  |  |  | 100.0% | 2,623 | 561 |
<!-- end -->

### fashion-mnist

<!-- table recall fashion-mnist -->
| ef | Recall@10 (±95%) | Queries/s (low to high) | p50 µs | p95 µs | p99 µs | Compared | hnswlib recall | Queries/s | p99 µs | FAISS recall | Queries/s | p99 µs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 93.5% ±0.7 | 21,295 (19,913 to 21,374) | 47 | 66 | 82 | 207 | 93.5% | 20,788 | 80 | 93.2% | 29,073 | 56 |
| 20 | 98.0% ±0.4 | 14,068 (13,191 to 14,257) | 71 | 97 | 114 | 297 | 97.9% | 14,032 | 120 | 97.9% | 18,945 | 104 |
| 40 | 99.5% ±0.2 | 8,776 (8,677 to 8,835) | 112 | 152 | 177 | 449 | 99.5% | 8,802 | 175 | 99.5% | 11,300 | 123 |
| 80 | 99.8% ±0.1 | 5,424 (5,341 to 5,518) | 181 | 250 | 285 | 697 | 99.8% | 4,882 | 413 | 99.8% | 6,829 | 208 |
| 160 | 99.9% ±0.1 | 3,092 (3,005 to 3,257) | 304 | 458 | 810 | 1,088 | 99.9% | 3,198 | 487 | 99.9% | 3,908 | 355 |
| 320 | 99.9% ±0.1 | 2,010 (1,961 to 2,127) | 477 | 685 | 820 | 1,695 | 99.9% | 2,155 | 898 | 99.9% | 2,020 | 885 |
| 640 | 100.0% ±0.0 | 1,301 (1,294 to 1,326) | 742 | 1,050 | 1,207 | 2,641 | 100.0% | 1,325 | 1,916 | 99.9% | 1,036 | 1,465 |
| exact scan | 100.0% ±0.0 | 320 (311 to 322) | 3,036 | 3,685 | 4,658 | 60,000 |  |  |  | 100.0% | 11,054 | 3,933 |
<!-- end -->

In the last row, the FAISS columns are its own exact scan. Its rate is for all 1,000 queries in one batch, its percentile for single queries.

## Against hnswlib and FAISS

<!-- table libraries -->
| Queries/s, ef 80 | This index | hnswlib, vectorized | hnswlib, as published | FAISS | FAISS exact scan, batch |
|---|---:|---:|---:|---:|---:|
| clustered | 39,030 | 35,923 | 25,806 | 24,341 | 2,573 |
| uniform | 13,829 | 14,148 | 10,157 | 16,204 | 2,623 |
| fashion-mnist | 5,424 | 4,882 | 3,023 | 6,829 | 11,054 |
<!-- end -->

**The recall agrees.** At every effort, hnswlib is within 0.6 points of this index. The three programs draw different levels, so small differences are normal.

**The speed was a surprise.** The plan expected to lose to both libraries. In the first run this index was far ahead of hnswlib, which looked wrong. The cause is in the source code of hnswlib 0.8.0: its SIMD distance functions and its prefetching are inside `#ifdef USE_SSE`, so they exist only on x86. On ARM it uses a plain loop, and the compiler may not vectorize that loop without `-ffast-math`. The main comparison therefore uses hnswlib built with this flag. The build as published is in a column of its own.

What these numbers mean:

- On this ARM processor, the index is about as fast as the vectorized hnswlib. The difference is within the noise of a shared machine.
- FAISS is faster on the images, where most of the time goes into long distance computations. Likely reasons are its NEON code with fused multiply-add. This index does not use that instruction, because the results would then differ from the ones in the browser. The reasons were not measured one by one.
- On x86, expect both libraries to be faster. That was not measured.
- Both libraries were called from Python. For the rates all queries go in one call, so this costs little. The percentiles come from single calls and include a few microseconds of Python.
- **A batch of exact searches can win.** On the images, FAISS turns 1,000 exact queries into one matrix multiplication, which the processor does in special hardware. It is faster than every graph here at effort 80 or more, and it has no misses. A graph pays off for single queries, and for more vectors.

## Build time and memory

<!-- table build -->
| Data | Build | hnswlib build | FAISS build | Vectors | Links | Saved file | hnswlib file | FAISS file | Unreachable nodes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| clustered | 7.3 s | 9.1 s | 9.6 s | 26 MB | 14 MB | 40 MB | 40 MB | 40 MB | 0 |
| uniform | 13.1 s | 16.8 s | 12.9 s | 26 MB | 14 MB | 40 MB | 40 MB | 40 MB | 0 |
| fashion-mnist | 18.4 s | 19.3 s | 16.7 s | 188 MB | 8 MB | 197 MB | 197 MB | 197 MB | 136 |
<!-- end -->

"Vectors" and "Links" are the memory that the index holds, counted from its arrays. The files of all three are about the same size, because all store the vectors and up to 32 links per node. Attributes need a few megabytes more.

"Unreachable" nodes have no path from the entry point on the ground layer. HNSW does not promise that there are none: when a full link list drops a link, that link may have been the only way. On the images it happens to about 2 in 1,000 nodes, and then more effort rarely finds them. An exact scan always does.

## More dimensions of noise

20,000 vectors, effort 32.

<!-- table dimensions -->
| Dimensions | Uniform: recall | Compared | Clustered: recall | Compared |
|---|---:|---:|---:|---:|
| 2 | 100.0% | 108 | 100.0% | 111 |
| 4 | 100.0% | 204 | 100.0% | 206 |
| 8 | 100.0% | 393 | 100.0% | 270 |
| 16 | 98.0% | 628 | 100.0% | 284 |
| 32 | 82.8% | 841 | 99.9% | 298 |
| 64 | 60.1% | 981 | 99.9% | 304 |
| 128 | 42.1% | 1,039 | 99.8% | 311 |
| 256 | 32.4% | 1,078 | 99.8% | 312 |
<!-- end -->

In uniform noise with many dimensions, the closest vector is hardly closer than an average one. A step to a neighbour then says little about the direction, and the search stops in a wrong place. Clustered data has as many components but far fewer real directions, so it stays easy. **An index like this must be measured on the data it is meant for.**

## What the choice of links is worth

"diverse" is the heuristic of the paper. "closest" links each node to its nearest neighbours.

<!-- table selection -->
| Data | Links chosen | Recall, ef 20 | Recall, ef 80 | Recall, ef 320 | Unreachable nodes |
|---|---:|---:|---:|---:|---:|
| clustered | diverse | 99.1% | 100.0% | 100.0% | 0 |
| clustered | closest | 67.6% | 83.2% | 97.6% | 116 |
| uniform | diverse | 28.8% | 62.1% | 91.3% | 0 |
| uniform | closest | 30.2% | 61.0% | 89.6% | 102 |
<!-- end -->

In clustered data, linking only to the closest nodes keeps the search inside one cluster. In noise there are no clusters to leave, and the difference is small.

## Filters

Each cell shows the average time at the lowest effort (16, 32, 64, 128 or 256) that reaches a recall of 95%. "only" means that no effort reached it, with the best recall. "random" attributes are spread evenly. "cluster" and "label" attributes belong to groups of similar vectors, so the matches are together and often far from the query.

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

- **Exact scan:** the time grows with the matches. It wins while few match.
- **Filter afterwards:** with few matches it starts again many times. At 1% it is over 100 times slower than the scan.
- **Walk through all:** the most reliable graph strategy, and the fastest with many matches.
- **Walk on matches:** compares the fewest vectors but reads many attributes. The matching nodes must be connected through at most one other node. At 10% they are. At 1%, and on the images with a label, they are not, and recall stays low at every effort.
- **Automatic:** a scan or a walk through all. On the images at 10% it chose the walk at effort 16, although the scan is about twice as fast. The matches are far from the query there, which the rule does not know. It also misses the case where walking on matches is best.

"Exact scan" and "Automatic" always return k results if k vectors match. The others can return fewer.

### The rule for the automatic choice

It was made from this separate data set (50,000 vectors, 32 dimensions, another seed) and not changed after the filter results above were seen:

<!-- table tune -->
| Data, attribute | Match | Exact scan | Filter afterwards | Walk through all | Walk on matches | Automatic |
|---|---:|---:|---:|---:|---:|---:|
| clustered, random | 1.0% | 6 µs (scan) | 741 µs (ef 16) | 320 µs (ef 16) | only 70.0% | 5 µs (scan) |
| clustered, random | 2.0% | 7 µs (scan) | 364 µs (ef 16) | 145 µs (ef 16) | only 93.0% | 8 µs (scan) |
| clustered, random | 4.0% | 14 µs (scan) | 172 µs (ef 16) | 80 µs (ef 16) | 73 µs (ef 64) | 20 µs (scan) |
| clustered, random | 8.0% | 25 µs (scan) | 76 µs (ef 16) | 42 µs (ef 16) | 31 µs (ef 16) | 24 µs (scan) |
| clustered, random | 16.0% | 46 µs (scan) | 54 µs (ef 16) | 17 µs (ef 16) | 34 µs (ef 16) | 18 µs (ef 16) |
| clustered, random | 32.0% | 96 µs (scan) | 19 µs (ef 16) | 11 µs (ef 16) | 21 µs (ef 16) | 15 µs (ef 16) |
| clustered, random | 64.0% | 193 µs (scan) | 8 µs (ef 16) | 7 µs (ef 16) | 21 µs (ef 16) | 8 µs (ef 16) |
<!-- end -->

A walk through all vectors makes about 7·ef·n/m comparisons for m matches among n vectors. Each takes about 4 times as long as in a scan, because the walk jumps through memory. So the scan is cheaper while m² < 28·ef·n.

## Many readers

The same index, searched by several threads at once. Clustered data, effort 80. The M4 has 4 fast and 6 slower cores.

<!-- table threads -->
| Threads | Queries/s | Low to high | Against one thread |
|---|---:|---:|---:|
| 1 | 30,344 | 30,031 to 30,583 | 1.0× |
| 2 | 54,107 | 52,705 to 63,386 | 1.8× |
| 4 | 102,085 | 90,480 to 102,990 | 3.4× |
| 8 | 147,545 | 147,254 to 154,458 | 4.9× |
<!-- end -->

## When each file was measured

The code of the index (`src/`) is the same in all of these commits. Later changes were in the comparison and the page.

<!-- table environment -->
| File | Date (UTC) | Commit | Load average at start | Uncommitted code |
|---|---:|---:|---:|---:|
| `results/recall.json` | 2026-12-24T00:12:15Z | e8fe00a | 3.10 3.83 4.32 | no |
| `results/compare.json` | 2026-12-24T00:16:05Z | e8fe00a | 3.63 3.86 4.29 | not recorded |
| `results/compare_stock_hnswlib.json` | 2026-12-24T00:18:25Z | e8fe00a | 5.15 4.13 4.31 | not recorded |
| `results/filter.json` | 2026-12-23T23:54:32Z | 1c11fd8 | 4.64 5.40 4.63 | no |
| `results/tune.json` | 2026-12-23T23:59:39Z | 1c11fd8 | 5.65 5.45 4.88 | no |
| `results/dimensions.json` | 2026-12-24T00:00:16Z | 1c11fd8 | 5.50 5.42 4.89 | no |
| `results/selection.json` | 2026-12-24T00:00:40Z | 1c11fd8 | 6.00 5.53 4.94 | no |
| `results/threads.json` | 2026-12-24T00:01:31Z | 1c11fd8 | 5.41 5.45 4.94 | no |
<!-- end -->
