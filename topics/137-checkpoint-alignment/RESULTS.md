# Recovery and timing results

The operator restored 27 points in every timed trial and all six process
exits on each host. Exiting at the first marker or before the SQLite commit
selected checkpoint 41. Exiting immediately after the commit selected 42.
Each host also passed both Rust tests, 12,600 snapshot and prefix checks
and one doctest. The two deliberately broken snapshots gave 19 and 34.

## Selection

- With a 40 ms delay, unaligned mode won for the latency of A's +7. It applied
  +7 before the scheduled sleep in every trial. Alignment deferred it until
  B's marker. The scheduling rule determines this difference.
- With no scheduled gap, both modes applied +7 within 0.02 ms. Treat them as
  tied for a 1 ms input latency target. Alignment saved fewer channel bytes.
- With 1 MiB pending, alignment saved 1 MiB of channel payload and had the
  lower median restore time on all three hosts. The Mac ranges overlap.
  On ARM Linux every aligned commit in this workload finished before the
  fastest unaligned commit. The x86 commit ranges were wide. These observations
  support a local storage tradeoff. They give no general completion-time winner.

## Measurements

Source commit `3f3f94a1afa23784c4610c384157b396c613035d`. Run `sh run.sh`
from the topic directory. Values in milliseconds are medians with minimum
and maximum. A bound covers every sample in the cell. The input column
shows the requested sleep and payload offered by B. The aligned snapshot
saves zero channel bytes. The unaligned snapshot saves the full B payload.

| Host | B delay / pending bytes | Mode | Apply +7 | Commit | Restore |
|---|---|---|---:|---:|---:|
| mac | 0 ms / 8 B | aligned | <0.02 | 0.58 (0.39 to 0.86) | 0.32 (0.21 to 0.50) |
| mac | 0 ms / 8 B | unaligned | <0.02 | 0.54 (0.45 to 0.74) | 0.29 (0.22 to 0.43) |
| mac | 40 ms / 8 B | aligned | 46.16 (41.60 to 50.04) | 47.23 (42.27 to 50.89) | 0.38 (0.27 to 0.60) |
| mac | 40 ms / 8 B | unaligned | <0.02 | 46.41 (42.54 to 50.86) | 0.39 (0.30 to 0.63) |
| mac | 40 ms / 1 MiB | aligned | 43.41 (40.39 to 50.03) | 44.16 (41.06 to 52.01) | 0.45 (0.27 to 1.23) |
| mac | 40 ms / 1 MiB | unaligned | <0.02 | 51.68 (44.43 to 52.16) | 0.61 (0.45 to 2.58) |
| arm | 0 ms / 8 B | aligned | <0.02 | 4.03 (3.86 to 4.09) | 0.16 (0.15 to 0.16) |
| arm | 0 ms / 8 B | unaligned | <0.02 | 4.04 (3.94 to 4.16) | 0.16 (0.16 to 0.17) |
| arm | 40 ms / 8 B | aligned | 40.07 (40.07 to 40.07) | 44.24 (44.10 to 44.36) | 0.16 (0.16 to 0.17) |
| arm | 40 ms / 8 B | unaligned | <0.02 | 44.12 (43.67 to 44.21) | 0.17 (0.16 to 0.17) |
| arm | 40 ms / 1 MiB | aligned | 40.07 (40.07 to 40.07) | 44.51 (44.04 to 44.78) | 0.17 (0.17 to 0.18) |
| arm | 40 ms / 1 MiB | unaligned | <0.02 | 49.56 (49.35 to 50.03) | 0.93 (0.91 to 0.95) |
| x86 | 0 ms / 8 B | aligned | <0.02 | 8.80 (6.44 to 75.34) | 0.38 (0.33 to 0.51) |
| x86 | 0 ms / 8 B | unaligned | <0.02 | 8.84 (4.88 to 770.50) | 0.40 (0.27 to 0.53) |
| x86 | 40 ms / 8 B | aligned | 40.11 (40.10 to 40.16) | 185.93 (69.40 to 632.93) | 0.40 (0.30 to 0.48) |
| x86 | 40 ms / 8 B | unaligned | <0.02 | 104.97 (48.53 to 1403.34) | 0.40 (0.31 to 0.45) |
| x86 | 40 ms / 1 MiB | aligned | 40.13 (40.11 to 45.59) | 98.78 (46.13 to 239.39) | 0.40 (0.35 to 0.52) |
| x86 | 40 ms / 1 MiB | unaligned | <0.02 | 89.58 (63.00 to 250.14) | 2.38 (1.79 to 2.80) |

Ten paired blocks per workload alternate execution order. Each trial starts
a new Python process with a fresh temporary database. Startup, payload
allocation and initial checkpoint creation precede the timer. Timing begins
at A's marker. Apply measures time to adding A's next record. Commit ends
when SQLite returns from commit with synchronous FULL. Restore measures
reopening the same file, reading state, closing, decoding and replay. OS caches
can be warm. The two 512 KiB messages each carry one four-byte value and
padding. The experiment stores both messages uncompressed.

The scheduled sleep represents a slow input. Timers can overshoot. Both modes
wait for B before publishing. A real priority barrier can overtake queued data.
This experiment measures one local transaction, with no network or competing
checkpoint. Host load, cache contents and disk latency were uncontrolled.
The full x86 range includes a commit over one second. The experiment cannot
assign its cause. Compare modes within each host.

| Name | CPU and OS | Python / SQLite | Rust |
|---|---|---|---|
| mac | Apple M5 Pro, macOS 26.7.3 arm64 | 3.13.16 / 3.54.0 | 1.93.1 |
| arm | ARM part 0xd40, Amazon Linux 2023 aarch64 | 3.9.25 / 3.40.0 | 1.98.1 |
| x86 | Intel Xeon Platinum 8488C, Amazon Linux 2023 x86-64 | 3.9.25 / 3.40.0 | 1.99.0 |

Python runs with assertions enabled. Rust uses edition 2024 and the default
test optimization level. [Python process exit](https://docs.python.org/3/library/os.html#os._exit)
bypasses normal cleanup. [SQLite atomic commit](https://sqlite.org/atomiccommit.html)
explains recovery of an interrupted write.
