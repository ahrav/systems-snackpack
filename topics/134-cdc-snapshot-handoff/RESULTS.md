# Topic 134 results

Both Linux hosts reproduced the missing-transaction control with PostgreSQL
16.10. A slot created after the scan emitted zero messages. The copy kept
A = 10 and B = 7. The live source held A = 11 and C = 4. Both tables had two
rows. Replaying the paired slot produced the exact source keys and quantities.

| Independent observation after reopening SQLite | Rows | Applied commits |
|---|---|---:|
| Writer exited after its first row, inside T | A = 10, B = 7 | 0 |
| Writer exited after committing T, before source acknowledgment | A = 11, C = 4 | 1 |
| Consumer read T again and retried | A = 11, C = 4 | 1 |

Both Linux runs decoded the update, delete and insert from pgoutput. The
source and sink used separate database engines. The final source query was
the oracle for inventory. A separate progress row counted applied commits.
After consuming through the end LSN recorded in SQLite, the paired slot
returned zero pending messages.

| Host | Runtime | Paired point → transaction end in the first run |
|---|---|---|
| Linux aarch64, kernel 6.12.115-140.213.amzn2023.aarch64 | PostgreSQL 16.10, Python 3.9.25, rustc 1.98.1 | `0/15038D8` → `0/1503A18` |
| Linux x86-64, kernel 6.12.116-143.222.amzn2023.x86_64 | PostgreSQL 16.10, Python 3.9.25, rustc 1.99.0 | `0/15038E8` → `0/1503A28` |
| macOS arm64, Darwin 25.6.0 | Python 3.13.16, rustc 1.99.0 | Native startup blocked at `initdb`: `shmget` returned `Operation not permitted`. |

All three hosts passed the SQLite teaching example, Rust unit test and
doctest. The bounded test explored 256 four-transaction histories and all 15
snapshot-cut/restart pairs per history, for 3,840 schedules per host. It
compared each applied prefix with a separate oracle that searches backward
for each key's most recent source assignment or deletion. Transactions
include repeated writes to one key, sparse end positions and deletes.

First-run source commit: `8c0c90c0ebf04fb1fe9a1b96b32a8ca62c736271`.
The three hosts verified the commit embedded in the scoped Git archive and
its SHA-256, `7eaf09c4f316ab8f68bbf357d7e52a8eb43aff8b251f0c9368c7b61e5e649322`.

The native workload has one source table and one three-row transaction.
The interruptions terminate the destination process. PostgreSQL keeps
running. The example uses the slot SQL interface to force redelivery and
acknowledgment. It tests correctness. It does not measure throughput,
retention duration, a Debezium deployment, source failover or power loss.
