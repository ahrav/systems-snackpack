# Rejoin and recovery results

All three hosts kept A1 removed and accepted C1 after atomic compaction.
Splitting compaction across commits let A1 return. Each host ran the same
source from `e6f38049857f307252f7ed877179954747d1f3a5` using `sh run.sh`,
`rustc --edition 2024 --test` and the default debug settings.

| Host | Rust | Python | SQLite |
|---|---|---|---|
| macOS 26.7.3 arm64 | 1.99.0 | 3.13.16 | 3.54.0 |
| Amazon Linux 2023 aarch64, CPU part 0xd40 | 1.98.1 | 3.9.25 | 3.40.0 |
| Amazon Linux 2023 x86-64, Xeon Platinum 8488C | 1.99.0 | 3.9.25 | 3.40.0 |

## Replay and restart

The first two lines from `python3 rejoin.py` discard the evidence.
The last two keep the vector. A visible membership check misses the
extra dot on line two.

```text
['A1']
['A1', 'C1']
[]
['C1']
```

B starts with an explicit A1 tombstone. A SQLite child converts it to
a prefix, then exits via `os._exit` at the chosen point. The parent opens
the database and merges each snapshot independently. Each host ran three
child exits, one per row. In this single-dot conversion, either encoding
alone proves that B removed A1.

| Exit point | Tombstone | Prefix | Old copy | Concurrent save |
|---|---:|---:|---|---|
| Before atomic commit | 1 | 0 | Empty | C1 |
| After atomic commit | 0 | 1 | Empty | C1 |
| After committing deletion alone | 0 | 0 | A1 | A1, C1 |

## Bounded checks per host

- Three Rust tests and one doctest passed. The overflow test expects a panic.
  Each of five steps selects one of three devices and one of four operations
  (save, remove or receive from either peer). All 248,832 histories passed.
  The log oracle compared five successor states and three delayed deliveries
  of the first snapshot per history, for 1,990,656 comparisons. Repeating the
  delayed merge left each result unchanged.
- C broadcast C1 before learning of B's removal. Each peer then sent an
  independent acknowledgment and a causally ordered marker. Of 60 legal
  delivery orders at B, both acknowledgments preceded C1 in 10. Both markers
  preceded C1 in zero. The model requires C1 to precede C's marker.
  The counts give no probability distribution for network traffic.

The tests model one article, complete snapshots, three fixed writers and
a process exit on local storage. They leave physical power loss, membership
changes and a real broadcast implementation outside the tested scope.
