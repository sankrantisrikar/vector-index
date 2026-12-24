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
<!-- end -->

### uniform

<!-- table recall uniform -->
<!-- end -->

### fashion-mnist

<!-- table recall fashion-mnist -->
<!-- end -->

In the last row, the FAISS columns are its own exact scan.

LIBRARIES_TEXT

## Build time and memory

<!-- table build -->
<!-- end -->

BUILD_TEXT

## More dimensions of noise

20,000 vectors, effort 32.

<!-- table dimensions -->
<!-- end -->

In uniform noise with many dimensions, the closest vector is hardly closer than an average one. A step to a neighbour then says little about the direction, and the search stops in a wrong place. Clustered data has as many components but far fewer real directions, so it stays easy. **An index like this must be measured on the data it is meant for.**

## What the choice of links is worth

"diverse" is the heuristic of the paper. "closest" links each node to its nearest neighbours.

<!-- table selection -->
<!-- end -->

SELECTION_TEXT

## Filters

Each cell shows the average time at the lowest effort (16, 32, 64, 128 or 256) that reaches a recall of 95%. "only" means that no effort reached it, with the best recall. "random" attributes are spread evenly. "cluster" and "label" attributes belong to groups of similar vectors, so the matches are together and often far from the query.

<!-- table filter -->
<!-- end -->

FILTER_LONG_TEXT

### The rule for the automatic choice

It was made from this separate data set (50,000 vectors, 32 dimensions, another seed) and not changed after the filter results above were seen:

<!-- table tune -->
<!-- end -->

A walk through all vectors makes about 7·ef·n/m comparisons for m matches among n vectors. Each takes about 4 times as long as in a scan, because the walk jumps through memory. So the scan is cheaper while m² < 28·ef·n.

## Many readers

The same index, searched by several threads at once. Clustered data, effort 80. The M4 has 4 fast and 6 slower cores.

<!-- table threads -->
<!-- end -->

## When each file was measured

<!-- table environment -->
<!-- end -->
