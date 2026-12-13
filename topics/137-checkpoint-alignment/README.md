# What this lesson is trying to teach

**Topic 137. Distributed checkpoint barrier alignment**

After a crash, a stream processor needs a saved state that agrees with each
input's restart position. A record the source has already sent might still be
waiting for the processor. Losing that record can leave a plausible total.

## If you remember only these things

- A barrier identifies a checkpoint and separates two parts of one input.
- Aligned checkpoints pause early inputs and drain the others to their barriers.
- Unaligned checkpoints save pending records alongside an earlier operator snapshot.
- Check record identities and order. Duplicate and missing values can cancel.
- Measure alignment delay, storage time and restart cost separately.

## Follow checkpoint 42

An operator adds points from two ordered inputs. Each source saves its next
record position. A sends +10, a barrier and +7. B sends +3, +5, a barrier and
+2. The next source offsets are 1 and 2, counting from zero. A restarted
source will replay +7 or +2 respectively.

![A reaches checkpoint 42 first. B's pending points are either processed before the freeze or stored in channel state.](barriers.png)

When A's barrier arrives, the operator has 10. B's +3 and +5 are in flight.
B has sent them and the operator has yet to count them. Suppose B's barrier
arrives 40 ms later.

**Aligned.** Pause A. Buffer +7 while applying B's +3 and +5. When B's barrier
arrives, freeze 18, forward the barrier and resume A. If the buffer fills,
the sender slows down. This is backpressure. At 50 MiB/s for 0.040 s the
sender would offer 2 MiB. Available space and flow control limit actual occupancy.

**Unaligned.** Freeze 10 on A's barrier. Forward the barrier promptly and
allow +7 to change the live total. Capture +3 and +5 in order as channel
state, the pending records needed by the frozen operator. A runtime that lets
barriers pass queued data must account for overtaken input and output buffers.
On restart, apply the saved channel data before processing new upstream traffic.
Both methods recover 18 before source replay and 27 after it.

The example has one operator, ordered markers, replayable inputs, one checkpoint
in progress and an order-independent sum. For a multi-stage job, check each edge.
A **consistent cut** is a set of process and channel states that could occur
together. Every pre-barrier send on an edge must have one matching receive
in the frozen history or one saved pending record. Later records come from
replay. A noncommutative operator also needs the relevant order guarantees.

A local freeze starts the snapshot. The coordinator can declare it complete
only after all required tasks persist their contributions and acknowledge.
Recover from the last complete checkpoint if a task fails earlier. External
writes need a coordinated commit or a durable way to ignore duplicates.

## Run the example

From this directory use Python 3.9+ with SQLite and Rust 1.93.1 or newer.
The script uses the standard libraries and runs outside Cargo too.

```sh
python3 demo.py
sh run.sh
```

```text
aligned 27 0
unaligned 27 0
lost B 19 -8
counted A twice 34 7
```

Saving just 10 loses eight points because B starts at +2. Saving 25 after
applying +7 counts it again on replay. Try replacing one +6 with a different
record worth +6. A sum comparison misses the error.

The Rust test enumerates the 252 ways to interleave two streams of five
arrivals each. Each has four data records and one barrier at any of five
positions. For each of 25 marker placements and both modes, an independent
oracle slices the original logs at the chosen offsets. It compares each
record's input, position and value in order, checks the total, and rejects
a prefix missing the last marker. Expect 12,600 mode and schedule pairs.

The Python experiment exits a writer at the first barrier, during an
uncommitted SQLite insertion and just after commit. The parent reopens the
database. Expect checkpoint IDs 41, 41 and 42 and 27 points in both modes.
Checkpoint 41 starts at zero. The transaction stands in for atomic publication
to one local store. This tests application exits. A distributed coordinator,
network faults, external effects and power loss require separate tests.

## Choose a mode

| Observation | Intervention | Check |
|---|---|---|
| Short alignment, busy storage | Keep alignment and reduce write demand | Bytes per completed checkpoint and write rate |
| Large gap under backpressure | Test unaligned snapshots or smaller buffers | Input wait, channel bytes, throughput and restore time |
| Occasional large gaps | Start aligned and switch after a timeout | Flink uses elapsed checkpoint time, which can exceed the local gap |
| First barrier arrives late | Trace upstream queues and long callbacks | Processing one record can delay either mode |

Compare the age of the latest completed checkpoint and time to catch up at
the same offered load. See [the measurements](RESULTS.md) for the limits of
this experiment. The Python schedule fixes when B releases data. It isolates
the cost to A and the extra channel I/O. A running Flink job can also change
barrier travel time.

## Primary sources

- [Chandy and Lamport, Distributed Snapshots, pp. 67 to 71](https://lamport.azurewebsites.net/pubs/chandy.pdf) defines channel state under ordered delivery.
- [Flink stateful stream processing](https://nightlies.apache.org/flink/flink-docs-stable/docs/concepts/stateful-stream-processing/) describes both recovery paths and external effects.
- [Flink checkpointing under backpressure](https://nightlies.apache.org/flink/flink-docs-stable/docs/ops/state/checkpointing_under_backpressure/) covers timeouts, buffer sizing, long records and limitations.
- [Flink monitoring](https://nightlies.apache.org/flink/flink-docs-stable/docs/ops/monitoring/checkpoint_monitoring/) separates first-barrier delay, alignment and persistence.
