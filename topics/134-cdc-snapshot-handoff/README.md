# What this lesson is trying to teach

Topic 134 covers change-data capture (CDC) during an initial table copy.
To build an inventory replica while writes continue, pair a consistent source
snapshot with a position in the change log. Copy the snapshot, apply complete
transactions from that position, and make retries safe.

## If you remember only these things

- Obtain the snapshot and starting position as one source-supported pair. A position sampled after the scan can skip a commit.
- Keep every scan reader on the same snapshot. A concurrent delete can remove a live row that still belongs in the initial copy.
- Install a complete snapshot generation before exposing it. Store each replayed transaction's end position with all of its destination effects.
- Size the retained log for the copy and catch-up interval. Track retained bytes, disk headroom, oldest snapshot and consumer lag. A consumer that applies work more slowly than the sustained incoming rate cannot catch up.

## A writer changes stock during the copy

The inventory starts with A = 10 and B = 7. The reader copies A. A writer
then changes A to 11, deletes B and inserts C = 4 in one transaction, T.
The reader finishes the scan and still sees B = 7. Its snapshot is a view of
committed rows at one boundary. It sees both original rows even though the
two queries ran at different times.

![Copy, concurrent inventory commit and replay at one sink.](handoff.png)

Replaying T after the copy gives A = 11 and C = 4. Creating a fresh slot
after the scan misses T and leaves A = 10 and B = 7. Both versions have two
rows. Compare keys, values and deletions at the same committed frontier.

A logical replication slot retains the source history a consumer requires.
An LSN identifies a byte position in PostgreSQL's write-ahead log (WAL). LSNs
can be sparse. A transaction that started before a snapshot can commit later.
The source decides which committed changes belong to the snapshot and which
belong to the stream. A start timestamp or a counter read in a separate query
cannot establish that relationship. [PostgreSQL logical decoding](https://www.postgresql.org/docs/16/logicaldecoding-explanation.html)

## Establish the cut

1. On a replication connection, issue
   `CREATE_REPLICATION_SLOT stock_slot LOGICAL pgoutput (SNAPSHOT 'export')`.
   Record the returned `consistent_point` and `snapshot_name`.
2. Keep the exporter open and idle until every copy reader imports that name.
   Each reader runs `BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY` and
   `SET TRANSACTION SNAPSHOT 'returned-name'` before its first query. It can
   then read its key ranges while the source accepts writes.
3. Load a fresh destination generation. Make the complete image and its paired
   position durable before publishing the generation. If the snapshot expires
   halfway through an incomplete copy, start a fresh generation and establish
   a new pair. A saved key range alone cannot recreate the original view.
4. Consume the slot from the paired point in commit order. Commit all row
   effects and their transaction end LSN together at the sink. Acknowledge
   the source only after this commit succeeds. [PostgreSQL replication protocol](https://www.postgresql.org/docs/16/protocol-replication.html) · [Snapshot import](https://www.postgresql.org/docs/16/sql-set-transaction.html)

One durable position suffices here because one writer applies an ordered,
gap-free stream from one source generation. A larger LSN says how far a reader
has seen. It proves applied progress only if every required earlier transaction
has completed. Scope progress to the source identity and generation. Parallel
consumers need a contiguous applied frontier or equivalent durable per-event
tracking. A destination transaction cannot also commit an arbitrary external
notification. That receiver needs a durable idempotency key or reconciliation.

## Restart at either side of the sink commit

| Interruption | Durable destination state | Action on redelivery |
|---|---|---|
| After the first row, before commit | Original inventory and snapshot position | Apply all of T |
| After commit, before acknowledgment | A = 11, C = 4 and end of T | Skip T and acknowledge durable progress |

Several rows share T's transaction boundary. If the sink advances progress
after the first row, a retry can skip the delete and insert. If it acknowledges
the source before committing any rows, the slot can advance past the only
copy of work the sink still needs. PostgreSQL itself can resend changes after
a crash. [Logical decoding and slot replay](https://www.postgresql.org/docs/16/logicaldecoding-explanation.html) · [Commit message format](https://www.postgresql.org/docs/16/protocol-logicalrep-message-formats.html)

## Choose a strategy

| Approach | Use it when | Cost |
|---|---|---|
| Pause writes | The table fits inside an acceptable write outage. Drain existing writers and establish the stream position while the pause still holds. | Every write path must honor the pause for the entire copy. |
| Pair an exported snapshot and a slot | Writers must continue and a full scan fits the retention budget. | Holding an old view delays row-version cleanup. Slot lag retains WAL. Slot invalidation requires a new baseline. |
| Copy chunks alongside the stream | Restarting a full scan costs too much or fresh changes must arrive during the copy. | The connector needs stable keys, durable progress and a rule for concurrent updates and deletes in each chunk. |

Debezium's PostgreSQL connector restarts an interrupted initial snapshot and
continues from the recorded position after a completed one. Its incremental
algorithm opens a snapshot window for a chunk. A streamed change for a
buffered key suppresses that key's snapshot row. This prevents a late read
from restoring old stock or resurrecting B. [Debezium PostgreSQL snapshots](https://debezium.io/documentation/reference/stable/connectors/postgresql.html#postgresql-snapshots)

## Run it

Save this example as `replay.py`, or use the copy in this directory.

```python
import sqlite3

db = sqlite3.connect(":memory:")
db.executescript("""
    CREATE TABLE stock(sku TEXT PRIMARY KEY, qty INTEGER);
    INSERT INTO stock VALUES ('A', 10), ('B', 7);
    CREATE TABLE progress(pos INTEGER, applied INTEGER);
    INSERT INTO progress VALUES (40, 0);
""")
for end in (80, 80):
    with db:
        pos, = db.execute("SELECT pos FROM progress").fetchone()
        if end <= pos:
            continue
        db.execute("UPDATE stock SET qty = 11 WHERE sku = 'A'")
        db.execute("DELETE FROM stock WHERE sku = 'B'")
        db.execute("INSERT INTO stock VALUES ('C', 4)")
        db.execute("UPDATE progress SET pos = ?, applied = applied + 1", (end,))
print(db.execute("SELECT * FROM stock ORDER BY sku").fetchall())
print(db.execute("SELECT * FROM progress").fetchone())
```

Run it with Python 3:

```sh
python3 replay.py
```

Expect `[('A', 11), ('C', 4)]` and `(80, 1)`. Positions 40 and 80 are teaching
values. The second delivery leaves the applied-transaction count at one.

Run the bounded model with the workspace Rust toolchain:

```sh
cargo test -p topic134-cdc-snapshot-handoff
```

Run the native case as an unprivileged user with PostgreSQL 16 server and
client binaries on PATH, a working local Unix socket and Python 3:

```sh
bash native.sh
```

The script starts a disposable private cluster, copies the two snapshot ranges
around a real writer commit and decodes the slot with the built-in pgoutput
plugin. It creates a second, late slot as a gap control. It then exits a
separate SQLite writer process inside the destination transaction and again
after commit. Each retry reads the slot again. The final read consumes only
through the durable end of T. Expect zero events from the late slot, applied
counts 0, 1, 1, and zero pending messages after acknowledgment. The source
query supplies the expected final inventory independently of the decoder.
[PostgreSQL slot SQL functions](https://www.postgresql.org/docs/16/functions-admin.html#FUNCTIONS-REPLICATION)

The decoder accepts this fixture's single transaction, fixed keys, two-column
schema and pgoutput v1 tuple subset. The native example exercises process
exit, initial copy and redelivery. Multi-primary replication, DDL, failover,
disk loss, and chunk-window algorithms require separate tests. See [results](RESULTS.md).
