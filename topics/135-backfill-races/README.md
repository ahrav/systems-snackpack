# What this lesson is trying to teach

Topic 135 covers backfills racing foreground writes. A backfill fills missing
data in existing rows while the application serves requests. Guard a saved
calculation with the source revision that produced it. On restart, resume
from the last durable decision about a row.

## If you remember only these things

- Compare the observed revision and install the result in one database operation.
- Enable every foreground writer, including inserts, before starting the scan. It must maintain the derived value or durably schedule its repair.
- Advance the scan checkpoint with the write, proof of completion, or durable retry. Resolve skipped and rejected rows.
- Before switching readers, compare the stored values and expected keys with the source under a consistent read. Check the retry queue as well.

## Product 42

A shop adds a price for a pack of two. The authoritative column is the unit
price in cents. The worker reads 1000 at revision 7 and computes 2000.
A foreground writer commits 1200 at revision 8 and writes the new pair price,
2400, in the same transaction. The worker resumes with 2000 in memory.

![The worker tries both writes after the same price change.](backfill.png)

An ID-only update affects one row and leaves the wrong price in storage.
This conditional update affects zero rows when the price changes. The
incarnation identifies a particular lifetime of a product ID. Assign a fresh
incarnation if the ID can be deleted and reused. Advance the revision on every
input change, even if the unit price later returns to its old value.

```sql
UPDATE price SET pair = :computed_pair
WHERE id = :id AND incarnation = :observed_incarnation AND rev = :observed_rev;
```

The condition and assignment must run in the same operation. A prior
`SELECT rev` leaves another opportunity for a writer to commit. PostgreSQL at
Read Committed waits for an overlapping writer. If that writer commits, the
database evaluates the condition on the updated row. If the writer rolls
back, the old revision can still match. This example depends only on inputs
in one row. A formula that reads other rows or configuration must also
account for changes to those inputs. [PostgreSQL transaction isolation](https://www.postgresql.org/docs/16/transaction-iso.html#XACT-READ-COMMITTED)

## Restart from known work

1. Establish the live write contract. Record an upper bound and scan by a stable, unique key in increasing order. New or late-committing rows below a saved cursor need live maintenance too.
2. For a saved calculation, apply the conditional update. On a mismatch, reread under the same write transaction. Finish a deleted product under this shop's deletion policy. Finish a current product if its pair price is correct. Otherwise recompute or record the key in a durable retry queue.
3. In that same transaction, persist the checkpoint. A process exit before commit rolls back the decision and progress. After commit, a retry reads the checkpoint and resumes from there. Each parallel range needs its own progress record or an equivalent record of outstanding gaps.
4. Drain the retry queue. For product 42, compute from its current row inside one update and remove the retry in the same transaction. Bound retries for hot rows and expose outstanding keys. A queue that accumulates work indefinitely prevents cutover.
5. Before switching reads, check the key set, missing values, semantic mismatches and unresolved retries at a consistent point. Keep live maintenance active. If writers invalidate asynchronously, reads during and after cutover need an explicit freshness contract, such as computing from the unit price until the pair price is ready.

For the single-table example, `SELECT id FROM price WHERE pair IS NULL OR
pair <> 2*unit` must return no rows at cutover. A cursor beyond 42 alone
says nothing about 42's value. `SKIP LOCKED` can also leave earlier keys
behind a cursor. A skipped key needs its own durable disposition or another
complete pass. [GitLab batched background migrations](https://docs.gitlab.com/development/database/batched_background_migrations/) · [PostgreSQL row locking](https://www.postgresql.org/docs/16/sql-select.html#SQL-FOR-UPDATE-SHARE) · [SQLite transactions](https://www.sqlite.org/lang_transaction.html)

## Choose the smallest correct write

| Method | Use it when | Cost |
|---|---|---|
| Compute in the row with `SET pair=2*unit` | The formula is cheap and all inputs are in this row. Use it for this shop. | Transactions hold write locks and produce database writes. Limit batch size. |
| Compute externally and condition on a revision | The transformation needs application code or substantial CPU. | Extra reads and rejected attempts under contention. A token must cover every input. |
| Read under a row lock and compute before commit | A short transaction must keep its input stable. | Foreground writers wait. Long computation extends lock duration. Acquire multiple locks in a consistent order. |

## Reproduce

From this directory, run:

```sh
python3 demo.py
python3 resume.py
cargo test -p topic135-backfill-races
# With PostgreSQL server and client binaries (initdb, pg_ctl and psql) on PATH:
python3 postgres.py
```

The first command prints `False 1 2000 2400` and `True 0 2400 2400`
(guard enabled, rows changed, stored price, expected price). The second
reopens SQLite after 15 process exits over three crash points and five
foreground histories. It also inserts a late key below the checkpoint
and uses the durable retry queue to complete it.

The Rust test enumerates 810 histories of two workers and two foreground changes.
Its oracle counts foreground events between capture and installation. The
PostgreSQL test waits for the server to identify the foreground session as
the worker's actual blocker. It checks the returned rows and final stored
prices after commit or rollback. [PostgreSQL lock diagnostics](https://www.postgresql.org/docs/16/functions-info.html#FUNCTIONS-INFO-SESSION)
