# Results

All three hosts passed the same committed example at
`470cf8f1651442f6fe5b30452a3a7d7edc356a50`. The Git archive contains the topic,
workspace manifest, and pinned toolchain. Its SHA256 is
`6db4e3f4fa7feb2d1312cb70ac28b48b293adbf53bf690cc050c95e9c2ddd006`.
Both Linux hosts checked that archive hash before extraction. Raw output and
source identities are under `results/`.

| Host | Architecture | Rust | Python | SQLite |
|---|---|---|---|---|
| Local macOS | arm64 | 1.93.1 | 3.13.16 | 3.54.0 |
| dev-dsk-ahrav-2b-7dc7bd93.us-west-2.amazon.com | aarch64 | 1.93.1 | 3.9.25 | 3.40.0 |
| xxl | x86_64 | 1.93.1 | 3.9.25 | 3.40.0 |

Each host passed five unit tests and one doctest. Release-mode Rust was
compared against the Python receipt-ledger oracle over 299,152 histories and
4,199,936 response/state fields. Exhaustive depth-five histories use twelve
events. A second family permutes eight core events; a third uses 10,000 seeded
length-24 traces. The trace generator uses seed 141.

Each host passed nine process-exit recovery cases. Exit code 73 was required
at every named injection point: before/after snapshot commit, before/after
source fence commit, after replay data before cursor, after cursor before
commit, after replay commit, and before/after activation commit. Recovery
preserved the original retry response 103, then committed the new balance 114.
Repeating snapshot/cutover preserved the newer target write.

The delayed-request experiment uses a pipe to pause a source request after
its early ownership read. The controller completes cutover before releasing
it. A fresh transactional guard rejected the request, leaving source/target
at 100/100. The intentional split-check variant accepted the stale effect and
left 1,100/100. This deterministic counterexample reproduced on all hosts.

## Scope

These are finite-model and application-process-exit correctness observations.
The two SQLite files run on the same machine. Each uses rollback journaling
and synchronous FULL; authority checking and mutation share a write transaction.
Distributed coordinator failover, network transport, replicated source
recovery, real database resharding, power loss, and production latency were
outside these experiments. There is no throughput comparison or performance
winner. The lesson's catch-up formulas use declared constant-rate assumptions.

Workspace validation and final published-head verification are retained with
the daily output. The initial shared Cargo cache denied an unpack write; the
successful validation uses a task-local Cargo cache. Original failure logs
remain in the retained daily output.
