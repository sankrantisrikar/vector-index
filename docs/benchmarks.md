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
| 10 | 93.8% ±0.5 | 121,392 (113,313 to 123,776) | 8 | 11 | 14 | 243 | 93.7% | 67,128 | 37 | 93.7% | 109,241 | 25 |
| 20 | 99.1% ±0.2 | 77,008 (65,190 to 79,290) | 13 | 18 | 25 | 311 | 99.1% | 53,599 | 46 | 99.0% | 69,782 | 35 |
| 40 | 100.0% ±0.0 | 48,295 (47,544 to 50,059) | 20 | 26 | 42 | 418 | 100.0% | 33,512 | 68 | 100.0% | 42,351 | 73 |
| 80 | 100.0% ±0.0 | 30,359 (29,854 to 30,766) | 32 | 42 | 47 | 592 | 100.0% | 23,003 | 70 | 100.0% | 21,820 | 100 |
| 160 | 100.0% ±0.0 | 13,674 (13,372 to 14,053) | 71 | 89 | 123 | 1,428 | 100.0% | 10,209 | 179 | 100.0% | 9,356 | 201 |
| 320 | 100.0% ±0.0 | 6,546 (6,362 to 6,601) | 151 | 181 | 232 | 3,114 | 100.0% | 4,741 | 365 | 100.0% | 3,332 | 671 |
| 640 | 100.0% ±0.0 | 2,950 (2,861 to 3,204) | 319 | 450 | 674 | 6,156 | 100.0% | 2,297 | 655 | 100.0% | 1,517 | 911 |
| exact scan | 100.0% ±0.0 | 1,743 (1,635 to 1,753) | 559 | 719 | 1,078 | 100,000 |  |  |  | 100.0% | 2,177 | 755 |
<!-- end -->

### uniform

<!-- table recall uniform -->
| ef | Recall@10 (±95%) | Queries/s (low to high) | p50 µs | p95 µs | p99 µs | Compared | hnswlib recall | Queries/s | p99 µs | FAISS recall | Queries/s | p99 µs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 17.8% ±0.9 | 73,493 (68,448 to 79,914) | 13 | 19 | 22 | 479 | 18.0% | 44,429 | 75 | 19.1% | 102,419 | 21 |
| 20 | 28.8% ±1.1 | 43,943 (38,509 to 44,259) | 23 | 32 | 37 | 796 | 29.4% | 26,560 | 64 | 31.0% | 51,016 | 32 |
| 40 | 44.8% ±1.1 | 22,611 (22,116 to 24,092) | 42 | 54 | 66 | 1,334 | 44.8% | 15,011 | 100 | 45.7% | 27,904 | 62 |
| 80 | 62.1% ±1.1 | 13,337 (12,946 to 13,432) | 74 | 89 | 103 | 2,290 | 61.7% | 8,351 | 186 | 62.5% | 13,879 | 99 |
| 160 | 78.8% ±0.9 | 7,023 (6,901 to 7,176) | 138 | 167 | 212 | 4,068 | 79.0% | 4,439 | 440 | 79.3% | 6,575 | 352 |
| 320 | 91.3% ±0.6 | 3,595 (3,571 to 3,607) | 272 | 318 | 397 | 7,359 | 91.4% | 2,310 | 812 | 91.0% | 3,100 | 442 |
| 640 | 97.3% ±0.3 | 1,750 (1,617 to 1,834) | 550 | 762 | 1,160 | 13,044 | 97.4% | 1,220 | 2,050 | 96.7% | 1,340 | 968 |
| exact scan | 100.0% ±0.0 | 1,618 (1,558 to 1,659) | 603 | 707 | 1,057 | 100,000 |  |  |  | 100.0% | 2,551 | 549 |
<!-- end -->

### fashion-mnist

<!-- table recall fashion-mnist -->
| ef | Recall@10 (±95%) | Queries/s (low to high) | p50 µs | p95 µs | p99 µs | Compared | hnswlib recall | Queries/s | p99 µs | FAISS recall | Queries/s | p99 µs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 93.5% ±0.7 | 19,672 (19,589 to 19,734) | 50 | 70 | 84 | 207 | 93.3% | 9,357 | 183 | 93.0% | 29,853 | 57 |
| 20 | 98.0% ±0.4 | 12,769 (12,029 to 13,100) | 78 | 107 | 131 | 297 | 97.7% | 6,620 | 219 | 97.7% | 19,129 | 82 |
| 40 | 99.5% ±0.2 | 8,003 (7,973 to 8,093) | 123 | 167 | 210 | 449 | 99.3% | 4,441 | 327 | 99.3% | 11,672 | 125 |
| 80 | 99.8% ±0.1 | 5,028 (5,002 to 5,051) | 195 | 271 | 316 | 697 | 99.6% | 2,865 | 589 | 99.6% | 6,786 | 236 |
| 160 | 99.9% ±0.1 | 3,104 (3,051 to 3,117) | 314 | 452 | 567 | 1,088 | 99.7% | 1,834 | 852 | 99.7% | 3,938 | 361 |
| 320 | 99.9% ±0.1 | 1,950 (1,878 to 1,952) | 502 | 718 | 876 | 1,695 | 99.7% | 1,152 | 1,678 | 99.7% | 2,205 | 635 |
| 640 | 100.0% ±0.0 | 1,012 (1,006 to 1,210) | 873 | 1,463 | 1,996 | 2,641 | 99.8% | 682 | 2,562 | 99.7% | 1,127 | 1,465 |
| exact scan | 100.0% ±0.0 | 274 (271 to 277) | 3,405 | 4,671 | 8,491 | 60,000 |  |  |  | 99.8% | 11,868 | 4,808 |
<!-- end -->

In the last row, the FAISS columns are its own exact scan.

LIBRARIES_TEXT

## Build time and memory

<!-- table build -->
| Data | Build | hnswlib build | FAISS build | Vectors | Links | Saved file | hnswlib file | FAISS file | Unreachable nodes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| clustered | 8.6 s | 17.1 s | 13.1 s | 26 MB | 14 MB | 40 MB | 40 MB | 40 MB | 0 |
| uniform | 18.9 s | 27.9 s | 15.6 s | 26 MB | 14 MB | 40 MB | 40 MB | 40 MB | 0 |
| fashion-mnist | 20.9 s | 42.6 s | 16.7 s | 188 MB | 8 MB | 197 MB | 197 MB | 197 MB | 136 |
<!-- end -->

BUILD_TEXT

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

SELECTION_TEXT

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

FILTER_LONG_TEXT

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

<!-- table environment -->
| File | Date (UTC) | Commit | Load average at start | Uncommitted code |
|---|---:|---:|---:|---:|
| `results/recall.json` | 2026-12-23T23:49:13Z | 1c11fd8 | 6.35 4.45 3.93 | no |
| `results/compare.json` | 2026-12-23T23:54:31Z | 1c11fd8 | 7.88 5.39 4.33 | not recorded |
| `results/filter.json` | 2026-12-23T23:54:32Z | 1c11fd8 | 4.64 5.40 4.63 | no |
| `results/tune.json` | 2026-12-23T23:59:39Z | 1c11fd8 | 5.65 5.45 4.88 | no |
| `results/dimensions.json` | 2026-12-24T00:00:16Z | 1c11fd8 | 5.50 5.42 4.89 | no |
| `results/selection.json` | 2026-12-24T00:00:40Z | 1c11fd8 | 6.00 5.53 4.94 | no |
| `results/threads.json` | 2026-12-24T00:01:31Z | 1c11fd8 | 5.41 5.45 4.94 | no |
<!-- end -->
