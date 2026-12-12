# Topic 135 results

On both Linux hosts, PostgreSQL 16.10 identified the foreground writer as the
backfill's actual blocker in all four histories. Each worker had read unit
price 1000 at revision 7. The foreground transaction changed it to 1200 at
revision 8 and set the pair price to 2400.

| Worker write | Foreground outcome | Rows changed | Final revision | Stored pair | Expected pair |
|---|---|---:|---:|---:|---:|
| Saved value, ID only | Commit | 1 | 8 | 2000 | 2400 |
| Saved value, revision guard | Commit | 0 | 8 | 2400 | 2400 |
| Current-row expression | Commit | 1 | 8 | 2400 | 2400 |
| Saved value, revision guard | Rollback | 1 | 7 | 2000 | 2000 |

The independent check used the foreground history to predict both the
returned row count and final row. The rollback control demonstrates that
waiting on a lock alone does not make the saved result stale.

## Restart observations

All three hosts passed the 15 SQLite process-exit cases. Each test crossed
one foreground outcome (unchanged, already current, invalidated, replaced
at the same key and revision, or deleted) with one exit point. An independent
connection checked the durable row, checkpoint and outstanding retry before
resuming. The final oracle checked the exact product IDs and both prices.

| Exit point while processing product 42 | Checkpoint on reopen | Retry key on reopen |
|---|---:|---|
| After the write or retry decision | 41 | None |
| After setting the checkpoint, before commit | 41 | None |
| After commit, before acknowledgment | 42 | 42 for invalidated and replacement rows |

Each run inserted a new product at key 40 after the scan reached 90. Its
foreground transaction durably queued key 40. Draining the queue installed
its pair price of 1400. Every run finished at checkpoint 90 with an empty queue.

All hosts passed two Rust unit tests and one doctest. The bounded test
checked 90 step orders times nine pairs of foreground actions. It used the
count of intervening foreground changes as an independent acceptance oracle.
The other test checked product identity and arithmetic at the largest
supported unit price.

| Host | Rust | Python / SQLite | PostgreSQL |
|---|---|---|---|
| Linux aarch64, kernel 6.12.115-140.213 | 1.98.1 | 3.9.25 / 3.40.0 | 16.10, all four lock waits verified |
| Linux x86-64, kernel 6.12.116-143.222 | 1.99.0 | 3.9.25 / 3.40.0 | 16.10, all four lock waits verified |
| macOS arm64, Darwin 25.6.0 | 1.99.0 | 3.13.16 / 3.54.0 | Sandbox denied the shared-memory call in initdb |

The first runs verified scoped Git archive commit
`dba0583da0cab6170fd6b2b4b872cf451874de35` and SHA-256
`d5f0448b5f18e8839b83886129399b850e373db6dd1b05b81caa79b2926591b1`.
The runs exercise row correctness and process recovery on one database.
They do not measure service throughput, production contention, failover,
or storage-device power loss.
