# Interview notes

## The code to know by heart

| Question it answers | Where |
|---|---|
| How does one layer get searched, and when does it stop? | `walk` in `src/search.rs`, `next` in `Scratch` |
| How are links chosen? | `select` in `src/select.rs` |
| What happens on an insert, step by step? | `insert`, `find_places`, `connect`, `link_back` in `src/insert.rs` |
| How is the level of a node decided? | `level` in `src/random.rs` |
| How are the links stored? | `Graph` in `src/graph.rs` |
| What does a filter mean, and who decides how to run it? | `auto` and `exact_limit` in `src/search.rs` |
| How is "visited" reset without clearing an array? | `start_round` in `Scratch` |
| Why can a damaged file not crash the program? | `from_bytes` and `check_structure` in `src/persist.rs` |

## Likely questions

**Why several layers?**
On one layer, a search far from its target needs many short steps. The upper layers have few nodes and therefore long links, like a motorway above local roads. Each layer has about 1/M of the nodes below it, so the number of layers grows with the logarithm of the size.

**Why does the search keep `ef` candidates and not only the best one?**
A greedy walk stops at the first node that has no closer neighbour. That is often a local minimum. A list of `ef` lets it go through worse nodes to get to better ones. More effort means more comparisons and higher recall.

**When exactly does it stop?**
When the closest waiting node is farther away than the worst of `ef` found nodes. The comparison must be strict. With "farther or equal" and `ef` = 1, the start node stops its own search. The first version had that bug. A test now checks that the upper layers lead close to the query.

**Why not link each node to its closest neighbours?**
In clustered data they are all in the same cluster, so nothing leads out of it. The heuristic skips a candidate that is closer to an existing link than to the new node. `results/selection.json` shows the effect.

**What if a thousand vectors are the same?**
They would fill each other's link lists and cut themselves off. Here an exact copy gets no node: its id is added to the first one. This depends on the insert finding the copy. If it does not, the copy becomes a normal node, which is still correct.

**Filter first, filter last, or filter while searching?**
Scan when few vectors match, because a scan reads memory in order. Otherwise walk through all nodes and keep the matching ones. Dropping afterwards must guess how much to fetch, and starts again when it guessed too low. Walking only on matches makes the fewest comparisons, but the matching nodes alone may not be connected.

**Where does the rule for the automatic choice come from?**
From a cost model with two measured numbers. A walk needs about 7·ef·n/m comparisons for m matches of n, and each takes about 4 times as long as in a scan. The numbers are from one data set, and the filter results from others. The model assumes that matches are spread evenly. It is wrong when all of them are far from the query.

**How does it compare with hnswlib and FAISS?**
The recall is the same at equal settings, which shows that the algorithm is right. On an Apple M4 the speed is about equal to hnswlib. That needs an explanation: hnswlib has its SIMD code and its prefetching only for x86, so on ARM it loses its main advantages. FAISS is faster on long vectors. On x86, expect to be slower than both. Two reasons are known: no prefetching, which needs unsafe code in Rust, and no fused multiply-add, which would give other results in the browser.

**When would you not use an index like this?**
For few vectors, for selective filters, and for large batches. In the benchmark, one matrix multiplication answers 1,000 exact queries on images faster than the graph does.

**Why does it fail on uniform noise?**
With many independent dimensions, the nearest and the average neighbour are almost equally far away. No link leads clearly closer, so the walk has no direction. Real data has structure and fewer effective dimensions than components.

**Is it safe to search while inserting?**
Not at the same time, and the compiler enforces it: a search borrows the index shared, an insert borrows it alone. A server could keep a lock around it, or build a new index and swap it.

**What would break first in production?**
There are no deletes. Then insert speed, because the build uses one thread. Then memory, because everything must fit.

## Three questions to answer without help

1. Draw two clusters. Insert a node between them with M = 2, once with the closest links and once with the heuristic. Which searches fail afterwards?
2. A filter matches 1% of the vectors, all in one cluster far from the query. What does each of the five strategies do, and what does it cost?
3. The file has a valid checksum, but one link points to a node that is not on that layer. What would happen without the structure check, and why does the checksum not help?

## Resume bullets

- Built an approximate vector search engine (HNSW) from scratch in Rust, with no unsafe code and no dependencies in the index. On 60,000 real images it finds 99.8% of the ten nearest neighbours at 5,400 queries per second on one thread, 17 times as fast as an exact scan, with the same recall as hnswlib at equal settings.
- Defined and measured five strategies for filtered search, and derived a cost rule that chooses between a scan and the graph. Tested the engine with over 40,000 corrupted index files, 16 deliberate bugs, and a check that browser and native builds give identical graphs.
