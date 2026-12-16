# Deficit round-robin for unequal costs

Charge the resource being shared. Request round-robin gives a 500-byte tenant
one quarter of service against a 1500-byte tenant when both stay backlogged.
DRR with equal quanta gives equal long-run charged service.

![Request order and byte allocation](service.png)

## Accounting contract

Jobs have positive u32 costs and FIFO order. Each tenant has a positive u32
quantum. A single owner completes a visit atomically; enqueue happens between
visits. A visit adds quantum, sends every affordable head job, and preserves
residual credit while queued work remains. Empty queues reset credit and leave
the active list. Reactivation appends once at the tail.

For a continuously backlogged tenant starting from zero, after r complete visits:
`service + deficit = r * quantum`. Residual deficit is below the next head cost.
Weighted quanta give weighted charged service. The u64 credit field holds the
sum of a residual below u32::MAX and a positive u32 quantum without overflow.
This implementation executes callbacks synchronously; panicking callbacks are
outside its recovery contract.

A quantum below the maximum job can cause visits without departure. Raising
quantum reduces visit count and increases bursts. Non-preemptible jobs, actual
versus estimated work, admission, queue bounds, and in-flight work need separate
contracts in a production service.

## Run

From this directory, with Rust 1.93.1 and Python 3:

```sh
sh run.sh measure
```

From the repository root:

```sh
cargo test -p deficit-round-robin
cargo run --release -p deficit-round-robin -- unequal 1500
python3 topics/140-deficit-round-robin/check.py target/release/deficit-round-robin
```

`python3 check.py` prints `AAABAAAB`, `[3000, 3000]`, and final deficits `[0, 0]`.
The batch oracle checks 25,600 initial-queue cases and 130,560 departures. It
sorts jobs by `(ceil(cumulative_cost / quantum), tenant, job_index)` independently
of mutable deficit accounting. Rust tests cover arrival/reactivation behavior,
idle reset, carry, weighted service, maximum values, and invalid zero inputs.
The batch oracle covers initially queued jobs; dynamic arrivals use explicit
regression traces.

## Experiment controls

Four policies: one-job RR and DRR quanta 500, 1500, 6000. Each process drains
32 FIFO queues of 4096 jobs, repeated 20 times. Equal costs are 512; unequal
costs alternate tenants at 500 and 1500; variable costs rotate the sequence
64, 128, 512, 1500 by tenant. Inputs and total work match across policies.
Allocation/enqueue and destruction are outside the timed drain. The timer
includes dispatch, visit counting, and callback accounting. Every iteration
checks bytes and job count. Each workload has one warmup per policy followed
by six fresh-process trials in alternating forward/reverse policy order.

Linux pins the measured child to the first allowed CPU; macOS has no affinity
control. Rust 1.93.1, edition 2024, opt-level 3, generic architecture target.
CPU frequency, thermal state, shared load and SMT siblings are uncontrolled.
Report median, min and max ns/job. A pairwise winner requires all six paired
ratios above 1.05; otherwise the result is unresolved under this rule. Comparisons
are descriptive across these three workloads and hosts, without a population
confidence claim. RR is a correct count scheduler; its fairness objective differs
from cost-based DRR.

The separate serial-service model examines the first 600000 bytes while two
tenants stay backlogged. It reports charged service, first completion and largest
observed intercompletion interval. Divide byte-clock intervals by the assumed
1000 bytes/us to obtain modeled time. Production request latency, Linux qdisc
performance, cost-prediction accuracy and parallel workers remain unmeasured.

## Sources

- [Original DRR paper](https://web.stanford.edu/class/ee384x/EE384X/papers/DRR.pdf): deficit, service accounting, work and delay.
- [Linux DRR manual](https://man7.org/linux/man-pages/man8/tc-drr.8.html): active classes, configuration and shaping integration.
- [Linux DRR source](https://github.com/torvalds/linux/blob/master/net/sched/sch_drr.c): activation and dequeue accounting. Main was inspected on 2026-12-16; deployed kernel behavior requires its revision.

See RESULTS.md for measured results and their source identity.
