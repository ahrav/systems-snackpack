# Topic 145. PostgreSQL replication slots and WAL retention

A logical consumer can acknowledge every available commit while PostgreSQL still needs
older write-ahead log (WAL) records. An open transaction can keep an earlier change
relevant to decoding. A log sequence number (LSN) identifies a position in WAL.

## Count the range once

Run `cargo run -p wal-retention` and `cargo test -p wal-retention` at the workspace root.
Use one timeline, one write position and valid logical slots with known positions and
protected files. Each range ends at the write position. The earliest restart determines
the union. The test counts individual byte positions independently for 23,409 slot pairs.

| Positions in MiB | Write | Restart | Confirmed | Gap | Restart span |
| --- | ---: | ---: | ---: | ---: | ---: |
| Billing | 256 | 64 | 252 | 4 | 192 |
| Analytics | 256 | 160 | 248 | 8 | 96 |

The largest acknowledgement gap is 8 MiB. Both slots together span 192 MiB.
Billing can confirm through 256 while the shared span stays at 192. If billing's
restart then reaches 256, analytics still needs the final 96 MiB.

## Check a primary

From this directory, run `psql -X -v ON_ERROR_STOP=1 -f slots.sql` with a read-only
connection to an authorized PostgreSQL 17 primary. Check the status before interpreting
a distance. Resample if positions moved out of order. Preserve missing values.

- `reserved` and `extended` indicate available files. Include inactive holders.
- `unreserved` signals possible removal at a checkpoint. Check the consumer now.
- `lost` means the slot is unusable. Verify a consistent rebuild and replay plan.
- Physical slots have no logical confirmation. A missing restart can mean a slot
  has never reserved WAL.

A finite `max_slot_wal_keep_size` can sacrifice continuity at checkpoint time.
The default of -1 leaves slot retention unlimited. Check `safe_wal_size` against
peak WAL generation and incident response time. Measure disk space separately.
Archiving, segment rounding, recycling and other slots affect that measurement.

## Reproduce the database check

Put PostgreSQL 17 binaries on PATH with the matching `test_decoding` module installed.
Run `python3 check_slots.py` here as an unprivileged user. It creates two temporary
clusters with private Unix sockets and TCP disabled. It ignores connection defaults
and stops each cluster on exit. Each run should end with `PASS`.

One writer stays open while two batches commit. The SQL decoder consumes each
batch. After the writer commits, the decoder reads the earlier change. The test
then switches 20 segments with a 16 MiB slot limit. Only the second schedule
adds checkpoints and extra decoding passes after switches 4, 8 and 12.
Run on an idle host. Additional background WAL or a long pause can change the
observed positions. Segment switches deliberately accelerate address changes.
They do not measure application throughput.

See [observations](results.md), PostgreSQL 17 [slot states](https://www.postgresql.org/docs/17/view-pg-replication-slots.html),
[WAL functions](https://www.postgresql.org/docs/17/functions-admin.html),
[limits](https://www.postgresql.org/docs/17/runtime-config-replication.html#GUC-MAX-SLOT-WAL-KEEP-SIZE),
[logical decoding](https://www.postgresql.org/docs/17/logicaldecoding-explanation.html),
[restart selection](https://github.com/postgres/postgres/blob/REL_17_12/src/backend/replication/logical/snapbuild.c#L1385-L1402)
and [confirmation](https://github.com/postgres/postgres/blob/REL_17_12/src/backend/replication/logical/logical.c#L1990-L1999).
