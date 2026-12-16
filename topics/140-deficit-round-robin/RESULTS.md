# Topic 140 results

Source commit: `8d7975804c15b0b3f171c57f97061aa5550bcf8c`.
Source archive SHA256: `97bdf3b9cb3d78351be08fb79f005024516a1c3e523527580f79c60790d78d05`.

Mac arm64, Linux aarch64 and Linux x86_64 each passed six Rust tests, one
doctest, 25,600 oracle cases and 130,560 departure comparisons. Each host ran
72 measured fresh processes and 12 warmups. Each process timed 2,621,440 jobs.
Source and runner hashes match across all hosts.

Linux ARM: 64 cores, CPU implementer ARM, model 1, revision r1p1, 2100 BogoMIPS;
the exposed lscpu metadata does not name a marketing model. Linux x86:
Intel Xeon Platinum 8488C, 192 vCPUs, two threads/core, KVM. Both run
Linux 6.12.120-145.219.amzn2023 and pin CPU 0. Local macOS 26.7.4 arm64 is unpinned. Its CPU brand query was denied; the
marketing model is unavailable in this run.
Rust 1.93.1, edition 2024, opt-level 3, generic target on each architecture.

## Measured scheduler drain time

Cells are median [minimum, maximum] ns/job from six process trials.
Nanoseconds measure elapsed wall time with Rust Instant. Workloads,
input sizes, timed boundaries, ordering and selection rule are in README.md.
Queues are warmed by enqueue outside timing. Host frequency, thermals, shared
load and SMT interference are uncontrolled. Values describe these implementations.

| Host | Workload | RR | DRR 500 | DRR 1500 | DRR 6000 |
|---|---|---|---|---|---|
| mac | equal | 2.88 [2.82, 3.05] | 3.36 [3.26, 3.76] | 1.79 [1.76, 2.10] | 1.86 [1.80, 1.94] |
| mac | unequal | 2.79 [2.77, 2.82] | 6.26 [6.18, 6.31] | 2.46 [2.42, 2.52] | 1.70 [1.67, 2.04] |
| mac | variable | 2.79 [2.77, 2.81] | 4.11 [4.04, 4.42] | 2.00 [1.99, 2.01] | 1.90 [1.88, 1.93] |
| arm | equal | 5.48 [5.42, 5.64] | 8.69 [8.64, 8.78] | 5.16 [5.11, 5.21] | 4.02 [3.97, 4.15] |
| arm | unequal | 5.45 [5.42, 5.51] | 15.18 [15.12, 15.69] | 6.52 [6.52, 6.53] | 4.14 [4.13, 4.20] |
| arm | variable | 5.46 [5.43, 5.58] | 10.26 [10.22, 10.41] | 5.62 [5.55, 5.75] | 4.05 [4.00, 4.17] |
| x86 | equal | 5.60 [5.24, 8.75] | 8.73 [7.79, 11.99] | 4.29 [3.98, 4.62] | 2.89 [2.79, 3.38] |
| x86 | unequal | 5.23 [5.20, 5.25] | 13.71 [13.65, 13.90] | 5.73 [5.70, 5.88] | 3.00 [2.93, 3.12] |
| x86 | variable | 5.23 [5.21, 6.26] | 9.05 [8.96, 9.16] | 4.38 [4.37, 4.42] | 2.99 [2.96, 3.03] |

DRR 6000 beat all three alternatives in every Linux workload under the rule
that all six paired ratios exceed 1.05. On macOS, DRR 6000 wins the unequal
workload; its comparisons with DRR 1500 are unresolved for equal and variable
costs. Both beat RR and DRR 500 there. Under unequal costs, RR beats DRR 1500
on Linux; RR supplies a different service-share policy. ARM RR versus DRR 1500
is unresolved for equal and variable costs. Full pairwise ratios are in summary.json.

## Calculated serial-service behavior

These numbers come from the independently derived departure trace. The assumed
resource serves 1000 bytes/us, with zero scheduler time and two continuously
backlogged tenants. Observe the first 600000 transmitted bytes.

| Policy | A bytes | B bytes | B first completion (us) | Largest A/B intercompletion interval (us) |
|---|---:|---:|---:|---|
| RR | 150000 | 450000 | 2.0 | 2.0 / 2.0 |
| DRR 500 | 300000 | 300000 | 3.0 | 2.0 / 3.0 |
| DRR 1500 | 300000 | 300000 | 3.0 | 2.0 / 3.0 |
| DRR 6000 | 300000 | 300000 | 7.5 | 6.5 / 7.5 |

For this resource and workload, quantum 1500 attains the same shares and observed
delay as quantum 500 with lower measured scheduler overhead on all three hosts.
Quantum 6000 reduces Linux scheduler overhead further and increases burst delay.
Selection therefore depends on the service-delay budget as well as CPU cost.
These traces establish policy behavior; they do not measure network or RPC latency.

## Scope

The oracle covers initial FIFO batches and positive costs. Arrival/reactivation
has explicit Rust regression traces. The scheduler has one owner and processes
non-preemptible jobs; it has no parallel worker or cost-estimation model.
Measurements exclude enqueue/allocation/destruction, real I/O and payload work.
Production qdisc performance, tail request latency and cost prediction remain
unmeasured. No practical nanosecond latency guarantee follows from ns/job.

## Repository validation

All six workspace gates passed: formatting, Clippy, library/binary/example tests,
doctests, benchmark compilation and documentation with warnings denied. Counts:
636 tests and 188 doctests. The shared Cargo registry denied a cache write;
validation used a task-local Cargo cache. An initial unchanged Topic 015 timer
assertion observed a zero-duration sample. The full prescribed retry passed.
Original failure logs remain in the daily output bundle.
