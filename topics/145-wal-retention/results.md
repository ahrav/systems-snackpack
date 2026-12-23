# December 23, 2026

Source commit `0133781dea967868502c61b7fda9acea35662ecf`.
The archive of this directory and the workspace lockfile has SHA-256
`eb338c9a8b736e10af5817b835458291e599af2245f6d6cdb6d6a00e43d4b556`.

Rust 1.93.1 with edition 2024 passed four tests in both debug and optimized
(`-O`) builds on macOS 26.7.4 arm64, Amazon Linux 2023 Arm (CPU part 0xd40)
and Amazon Linux 2023 x86-64 (Xeon Platinum 8488C). Each build checked
23,409 ordered pairs against an explicit count of the covered byte positions.
The executable printed shared spans of 192, 192 and 96 MiB for the three
two-slot samples.

Each Linux host ran both schedules once in separate PostgreSQL 17.12 clusters
built from [upstream source](https://ftp.postgresql.org/pub/source/v17.12/).
Each used `test_decoding`, 1 MiB segments and a 16 MiB slot limit. The local
macOS sandbox denied the shared memory request during cluster initialization.

| Billing observation | Arm | Xeon |
| --- | ---: | ---: |
| First 2,048 committed rows, restart span in bytes | 2,235,192 | 2,235,192 |
| Next 2,048 rows, cumulative span | 4,475,608 | 4,475,608 |
| After the older transaction committed and decoding progressed | 176 | 176 |
| Before final checkpoint, no intermediate checkpoints | 20,609,376 | 20,609,368 |
| Before final checkpoint, with three intermediate checkpoints and reads | 8,388,536 | 8,388,536 |

The acknowledgement gap was zero at each observation. After the final
checkpoint, billing was lost in the first schedule and reserved in the second.
Analytics stayed idle and lost its required WAL in both. The first exploratory
test incorrectly expected both schedules to preserve billing. These checks
retain both outcomes. A switch advances the WAL address across an unused
segment tail. These distances cannot predict disk consumption or elapsed time.
The experiment varies checkpoints and decoding together. It does not isolate
the cost of either operation or model downstream application durability.
