# File-backed join results

Both joins passed 1,568 pair-multiset comparisons per host against a nested-loop oracle (14 left inputs × 14 right inputs × 4 capacities × 2 policies). A short final record raised an I/O error. The timed runs also matched independent per-key counts and sums of packed row identities. Both methods yielded 13 pairs in the running example.

Each process generated and closed two buffered input files before starting its timer. Timing includes opening inputs, partition writes and reads, table builds, probe rescans and consuming every pair in a checksum. File deletion and input generation fall outside the timer. Each record is eight bytes. One warm-up per policy preceded twelve timed fresh processes per policy and workload. Execution order alternated within each host. All used rustc 1.93.1, edition 2024 and opt-level 3. Native temporary directories used normal buffered I/O. Cache eviction, CPU affinity, clock frequency and device traffic were uncontrolled.

| Workload | Input and build capacity | Chunk policy | Adaptive policy |
|---|---|---|---|
| Uniform | Both sides have one row per key 0 through 32,767. Capacity 256. | 65,536 partition records written, 2,097,152 probe visits. | 458,752 partition records written, 32,768 probe visits. |
| One-sided | Left has 32,768 copies of 7. Right has two copies of 7 and 32,766 even keys. Capacity 256. | Builds 128 chunks for key 7 and opens the two-row probe file 128 times. | Builds one table with two right rows and probes it with 32,768 left rows. |
| Two-sided | Left has 4,096 copies of 7. Right has 256 copies. Capacity 64. | One ineffective split, then 64 chunks and 16,384 probe visits. | Same split, chunks and visits. Both emit 1,048,576 pairs. |

The table gives median elapsed milliseconds and the middle 50% of trials. A workload winner requires a median at least 10% lower and a win in at least 10 of 12 paired trials. A tie means this descriptive rule could not separate the policies. It is not a statistical equivalence test.

| Host | Workload | Chunk median [Q1, Q3] | Adaptive median [Q1, Q3] | Adaptive faster | Result |
|---|---|---:|---:|---:|---|
| mac | uniform | 36.26 [35.57, 37.20] | 164.02 [162.58, 165.41] | 0/12 | chunk |
| mac | one-sided | 21.25 [20.95, 21.51] | 2.20 [2.14, 2.28] | 12/12 | adaptive |
| mac | two-sided | 13.06 [12.75, 13.96] | 12.97 [12.89, 13.57] | 5/12 | tie |
| arm | uniform | 35.77 [35.63, 35.80] | 28.74 [26.94, 30.10] | 12/12 | adaptive |
| arm | one-sided | 2.60 [2.59, 2.62] | 1.59 [1.57, 1.60] | 12/12 | adaptive |
| arm | two-sided | 3.09 [3.08, 3.10] | 3.09 [3.08, 3.12] | 5/12 | tie |
| xxl | uniform | 27.24 [27.04, 27.52] | 22.59 [22.16, 22.98] | 12/12 | adaptive |
| xxl | one-sided | 2.03 [1.99, 2.10] | 1.20 [1.17, 1.26] | 12/12 | adaptive |
| xxl | two-sided | 2.81 [2.75, 2.86] | 2.76 [2.73, 2.80] | 9/12 | tie |

The Mac used an Apple M5 Pro on Darwin 25.6.0. The Linux hosts ran Amazon Linux on AArch64 (ARM implementer 0x41, part 0xd40) and x86-64 (Intel Xeon Platinum 8488C). Results cover these file-backed joins in their native temporary directories. The uniform workload exchanges fewer probe visits for more temporary files and partition writes. CPU architecture, filesystem, caching and host activity varied together. These timings cannot isolate their individual effects.

The build-row cap excludes the input vectors, hash buckets, duplicate vectors, I/O buffers and filesystem cache. Rows written count application records, not physical device I/O. Normal process exit removes the scratch directory. Exhausting temporary storage returns an I/O error.

Measured source commit: `15885afca774cf92671e4d08dda1798537489dd3`.
