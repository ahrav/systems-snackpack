# What this lesson is trying to teach

A hedge starts a second copy of a slow request while the first is still running. The client accepts the first result that satisfies the read contract. For Topic 132, that contract is a read of version 17 of an immutable object. Two measurements determine whether hedging helps. How often is the backup fast enough when the primary is slow? How much worker time does the service spend per successful read?

## If you remember only these things

- Launch a backup only while the primary is still outstanding and a second attempt can meet the remaining deadline.
- Measure joint latency. The backup's usual speed can give a misleading estimate of its speed during a shared stall.
- Timestamp the winning reply and the release of the losing worker. Cancellation can take effect well after the client returns.
- Compare the latency target, attempts per read and worker time per success. Count work from failed logical reads in the numerator when failures occur.

## Follow one read

Replica A starts at 0 ms and needs 40 ms to finish. At 8 ms the client still needs the value and starts replica B. B needs 4 ms. At 12 ms the client accepts version 17 from B and asks A to stop. A releases its worker at 24 ms.

![A runs from 0 to 24 ms. B runs from 8 to 12 ms. The client accepts B at 12 ms.](hedged-read.png)

The client waited 12 ms. The service used 28 worker-ms across two attempts. Keeping A alone would have used 40 worker-ms. If A ignored cancellation, the same 12 ms reply would cost 44 worker-ms. A worker waiting for I/O can be occupied while using little CPU. Measure CPU, bytes and downstream work separately when those resources limit capacity. [gRPC cancellation guide](https://grpc.io/docs/guides/cancellation/)

## Calculate the chance of missing a deadline

Let A and B be the service durations and d the hedge delay. Assume both replicas can start immediately and return an acceptable value. The reply arrives at `min(A, d + B)`. For a target t ≥ d, the miss probability is

```text
P(A > t and B > t − d) = P(A > t) × P(B > t − d | A > t).
```

Each replica takes 4 ms on 95% of reads and 40 ms on 5%. With d = 8 ms and t = 20 ms, the model launches a backup for 5% of reads. Independent slowdowns give a 0.25% miss rate. Perfectly shared slowdowns give a 5% miss rate. The same launch rate buys very different outcomes. Dean and Barroso report a BigTable workload in which delayed hedges reduced tail latency with a measured 2% increase in requests. The result depends on that workload. [The Tail at Scale](https://research.google/pubs/the-tail-at-scale/)

## Run the accounting example

Run this shell command with Python 3.

```bash
python3 - <<'PY'
def read(primary, backup, delay, lag):
    if delay is None or primary <= delay:
        return primary, primary, 1
    reply = min(primary, delay + backup)
    release = reply + lag
    work = min(primary, release) + min(backup, release - delay)
    return reply, work, 2

for case in [(40, 4, None, 12), (40, 4, 8, 12),
             (40, 4, 8, 40), (40, 40, 8, 12), (8, 4, 8, 12)]:
    print(read(*case))
PY
```

Expected output is (client ms, worker-ms, attempts).

```text
(40, 40, 1)
(12, 28, 2)
(12, 44, 2)
(40, 80, 2)
(8, 8, 1)
```

In the fourth row A wins at 40 ms, and B finishes at 48 ms before cancellation would take effect at 52 ms. In the last row the model processes A's completion at the threshold before dispatching a backup. A real timer and a reply can race. Count actual launches.

## Choose a policy

| Policy | Use it when | Cost |
|---|---|---|
| One attempt | The replicas share the slow dependency or capacity is tight. | Isolated primary stalls reach the caller. |
| Delayed hedge | A slow primary often has a fast eligible backup and enough time remains. | A late launch saves fewer reads. An early launch duplicates more work. |
| Immediate duplicate | The deadline leaves little time to wait and spare capacity covers two attempts. | Every ordinary read starts twice. |
| Retry after failure | The first attempt has failed and there is time for another. | Waiting for failure can consume most of the deadline. |

Use the same logical deadline and consistency requirement for every attempt. A fast stale value cannot satisfy a versioned read. A mutation needs an operation identity and atomic duplicate suppression before irreversible effects occur. A cancellation cannot undo a committed write. gRPC supports a common deadline, an attempt cap, a hedge delay and server pushback. Check the client implementation before relying on a configuration. [gRPC request hedging](https://grpc.io/docs/guides/request-hedging/)

Keep an unhedged control cohort. Accepted winner times omit the losing attempts' natural finish times, so they bias a threshold calibrated from primary latency. Measure backup launches, acceptable wins, deadline misses and actual worker release. Compare at matched offered load before rollout. Queue growth can erase a per-read gain.

## Reproduce the experiment

From this topic directory, run the following commands with Python 3.9+ and a Rust toolchain supporting edition 2024 and let chains (1.88+).

```bash
sh run.sh > requests.csv
python3 summarize.py requests.csv > blocks.csv
```

The Rust tests compare closed-form accounting to an independent tick-by-tick occupancy simulation, including zero durations, ties, and cancellation after natural completion. The Python replay measures elapsed time with a monotonic clock on two local worker threads. It submits one logical read at a time, waits for the winner, signals cancellation, then waits for both workers to release before the next read. Workers wait on timers. Each successful reply carries version 17.

Each block uses the same shuffled 400 pairs for every policy. Each replica is slow on 20 pairs. The independent trace has one jointly slow pair. The shared trace has 20. There are four fresh processes per policy and workload, with five warmup reads per process and balanced policy order. The resulting file has 12,800 measured reads and 32 process summaries. The 20 ms target is an observation threshold. Every read runs to its first valid reply.

Choose among policies that meet a per-block p99 target of 20 ms and at most 1.10 attempts per logical read. Among qualifying policies, prefer lower occupied worker time per success. If all fail the latency target, report the miss and compare the cost of keeping the existing single-attempt policy. See [results and variability](RESULTS.md).
