# Hash joins that spill under skew

An equality join emits one pair for every matching left and right row. With a build capacity of three rows, six occurrences of key 7 require two chunks. Two probe rows for 7 produce six pairs per chunk. Key 2 contributes one more pair. The thirteen pairs have distinct row identities.

![Partition sizes and chunk replay](skew.png)

Both policies split oversized inputs into paired temporary files by the same key bit. The chunk policy makes at most one partitioning pass, builds a hash table for each left chunk, and rereads the right file per chunk. The adaptive policy first checks whether either side fits. If the left side fits, it builds left. If only the right fits, it builds right and restores output orientation. Otherwise it tries successive bits until the largest child stops shrinking or it reaches eight bits. It applies the stop rule to that child. Disjoint chunks preserve every duplicate match.

An even distribution can make another split worthwhile. One failed bit can also group distinct keys by chance. All copies of one key stay together at every depth. Compare additional partition writes against the probe rows another chunk pass would reread. When both sides contain many copies, the output itself can dominate. A pure equality count can aggregate frequencies. Returning row pairs requires preserving occurrences. An ordered merge can exploit sorted inputs, though a large duplicate group still needs replay or buffering.

Each temporary record contains a little-endian 32-bit key and 32-bit row identity. The row cap bounds the build occurrences retained in a chunk. A production byte limit must also account for buckets, duplicate vectors, allocator overhead, buffers and live input/output. This demonstration retains generated inputs and temporary files through the run. Scratch space and file buffers need separate budgets.

From the workspace root:

```sh
cargo test -p topic123-hash-join-skew
cargo build --release -p topic123-hash-join-skew
target/release/topic123-hash-join-skew example chunk
target/release/topic123-hash-join-skew example adaptive
python3 topics/123-hash-join-skew/compare.py target/release/topic123-hash-join-skew
```

Both example commands print 13 pairs and the same identity checksum. The chunk policy builds at most three rows. The adaptive policy builds the two-row right side of the hot partition. The test checks complete pair identities against nested loops. The benchmark checks every timed count and checksum against independent per-key frequency calculations.

SQL Server describes role reversal and recursive spill. PostgreSQL documents disabling batch growth after an ineffective split and allowing an oversized batch. These implementations make different memory guarantees. [SQL Server join algorithms](https://learn.microsoft.com/en-us/sql/relational-databases/performance/joins?view=sql-server-ver17) · [PostgreSQL executor source](https://doxygen.postgresql.org/nodeHashjoin_8c_source.html)
