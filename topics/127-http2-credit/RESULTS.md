# Topic 127 results

On December 3, 2026 each host passed both Rust tests and the serialized-frame checks. The two schedules used the same 400 body/window combinations per host.

| Host | Rust | Python | Write-before-read cycles | Independent-read completions |
|---|---|---|---:|---:|
| Darwin 25.6.0 arm64 | 1.93.1 | 3.13.16 | 64/400 | 400/400 |
| Linux 6.12.115 aarch64 | 1.98.1 | 3.11.15 | 64/400 | 400/400 |
| Linux 6.12.115 x86_64 | 1.99.0 | 3.11.15 | 64/400 | 400/400 |

All 400 Rust predictions matched hyper-h2 4.4.1 on each host. Each direction independently used stream credit 7, 16,384, 65,535 or 80,000. For initial usable credit n, body sizes were 0, n−1, n, n+1 and 2n+1. Eight of the twenty choices exceed credit per direction. Their 8 × 8 combinations account for the cycles. The fraction describes this grid only.

The [README](README.md) commands build with `rustc --edition=2024` and rustc's default optimization and target settings. Each case is a single-threaded, in-memory computation over the grid values. The counts in this table follow from the grid, so the table identifies each host by operating system, architecture and toolchain.

The separate trace exercised a sibling stream, a stream-only update, a serialized update withheld from the sender, both final bytes and padding. The harness models consumption with counters, immediately delivers frames except for the withheld update, and manually replenishes credit. It tests protocol state and scheduling in memory. Socket buffering, gRPC scheduling, latency and throughput remain outside this experiment.
