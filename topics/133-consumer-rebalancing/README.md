# Consumer rebalancing with in-flight work

## What this lesson is trying to teach

A partition can move to a new consumer while the old consumer still has work in flight. Recovery requires a safe restart position and a rule for admitting writes at the destination.

### If you remember only these things

- Commit the next safe restart position after the required effects are durable.
- Kafka checks group membership for managed offset commits. A database checks its own write conditions.
- A fence rejects a former owner. A deduplication key identifies an already-applied event. A former owner can present an unseen event, and a current owner can repeat an event.
- Plan for abrupt ownership loss. The old process can miss the graceful revocation callback.

## One inventory change, two workers

A partition is an ordered log. Stock begins at 10. Record 40 adds five units. Consumer A polls it and gives it to a worker. The worker stalls. Kafka transfers partition 0 to B, which starts at the stored position, 40. B adds five and commits 41. A then resumes and adds five. The unguarded database now holds 20. A's failed offset commit leaves that database write intact.

![Kafka handoff with and without a stock write guard](handoff.png)

With the classic group protocol, the offset commit carries a member ID and group generation. The newer consumer protocol uses a member epoch. Neither protocol installs a corresponding check in an external database. [Kafka offset-commit schema](https://raw.githubusercontent.com/apache/kafka/4.1.0/clients/src/main/resources/common/message/OffsetCommitRequest.json)

## Put the check where the stock changes

Keep the active grant, restart position and stock together. A trusted assignment authority issues ordered, nonreusable grants for the partition and its stream incarnation. Assume only authorized assignments can install a grant. The example supplies grants 7 and 8 explicitly. It does not implement the authority. A delayed installation of 7 cannot replace 8. Every worker captures the grant that authorized its original delivery.

On assignment, install the grant and load durable progress before dispatch. Seek the consumer to the database position when the database owns recovery. The owner can then perform this conditional write for record 40. The dense example uses `pos + 1`.

```sql
UPDATE inventory
SET stock = stock + 5, pos = pos + 1
WHERE grant_id = 8 AND pos = 40;
```

If A commits before the grant changes, B inherits its result. Once the installation of 8 commits, writes carrying 7 affect zero rows. The sink handoff and Kafka's reassignment have separate times. Serialize the grant check with the effect. Reading the grant and issuing an unconditional update later opens a race. A zero-row result can mean stale owner, replay or gap. Reconcile the durable cursor and assignment before deciding whether to stop, acknowledge or retry. [SQLite isolation](https://www.sqlite.org/isolation.html)

Run this from the topic directory with Python 3. Use a new database file for each run.

```sh
d=$(mktemp -d)
python3 inventory.py "$d/stock.db" init
python3 inventory.py "$d/stock.db" install 8
python3 inventory.py "$d/stock.db" attempt 7 40 5
python3 inventory.py "$d/stock.db" attempt 8 40 5
python3 inventory.py "$d/stock.db" state
python3 check_inventory.py
```

The old callback tries first, while record 40 is still unseen. The install prints 1. The attempts print 0 and 1. The final row is `8 41 15 20` (grant, restart position, guarded stock, unguarded stock). The oracle also tries gaps, duplicates, old grants and both orders of handoff.

## Parallel work and sparse offsets

Turn off auto-commit when dispatching unfinished work to other threads. Keep the Kafka consumer on its poll thread. Register each delivery in partition order, and accept worker completions only for their original assignment. Commit the earliest unfinished offset, or the next fetch position after the completed batch. Track effects in delivery order. Kafka can skip offsets after compaction or when filtering transactional records. For offsets 40 and 43, completing 43 first leaves the safe position at 40. Once both finish, it can advance to 44. Use the client's next-offset metadata when available. The SQL example assumes dense, ordered input. The Rust tracker handles sparse deliveries and out-of-order completion. [Kafka consumer API](https://kafka.apache.org/41/javadoc/org/apache/kafka/clients/consumer/KafkaConsumer.html)

```sh
cargo test -p topic133-consumer-rebalancing
```

On graceful revocation, stop dispatch for the affected partitions. Bound the drain of existing work. Commit only durable progress while membership permits it. On loss, discard the old assignment's local completions and recover from durable state. A cooperative rebalance can leave other partitions assigned. In Java, override `onPartitionsLost` when your revocation handler commits offsets because the default calls that handler. [Kafka rebalance callbacks](https://kafka.apache.org/41/javadoc/org/apache/kafka/clients/consumer/ConsumerRebalanceListener.html)

## Choose the recovery boundary

| Workload | Recovery rule | Cost |
|---|---|---|
| Ordered database projection | Store its cursor and effect in one transaction. Fence the partition if writes from a former owner must stop. | Per-partition serialization. A slow record can hold up later work. |
| Independent, replayable effects | Atomically insert a unique event ID with the effect, then commit Kafka progress. Retain IDs through the full replay window. | Storage per event. An unseen stale write still needs an authority check when ownership matters. |
| Kafka input and Kafka output | Use a Kafka producer transaction for output plus consumed offsets with group metadata. Downstream readers use `read_committed`. | Transaction coordination. An external database or HTTP call needs its own replay contract. |
| Short, bounded handlers | Drain the revoked partitions before relinquishing them. Keep durable replay protection for abrupt loss. | Draining adds handoff delay. A crash can interrupt the drain. |

[Kafka delivery semantics](https://kafka.apache.org/41/design/design/#semantics)

## Run the broker example

Use a Kafka 4.1.0 binary distribution, a JDK 17 or newer with `java` and `javac` on PATH, and Python 3 with SQLite. From the topic directory on macOS or Linux:

```sh
d=$(mktemp -d)
base=https://archive.apache.org/dist/kafka/4.1.0
name=kafka_2.13-4.1.0.tgz
curl -fLsS "$base/$name" -o "$d/$name"
curl -fLsS "$base/$name.sha512" -o "$d/$name.sha512"
cat "$d/$name.sha512"
shasum -a 512 "$d/$name"
# Compare the printed SHA-512 values before extracting.
tar xzf "$d/$name" -C "$d"
python3 broker.py "$d/kafka_2.13-4.1.0"
```

The script starts a private, one-node broker on loopback and stops it after the run. Two subscribed Java consumers use the classic protocol. A stops polling after reading record 40. B reads the same offset, updates SQLite and commits 41. A's delayed callback then writes under both policies and tries to commit 40. Expect a failed old commit, broker position 41, guarded stock 15 and unguarded stock 20. Each SQLite call opens the same file in a fresh process. The group generation is recorded independently from the application's two grants. See [results](RESULTS.md).
