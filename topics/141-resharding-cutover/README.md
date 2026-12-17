# Topic 141: Resharding cutover

Transfer a single account range from source epoch 7 to target epoch 8 while
preserving acknowledged effects and retry results. Source fencing serializes
with each write. Target activation requires the complete source log prefix
through the final fence. Snapshot retries preserve committed target progress.

## Run

From the workspace root, with Rust 1.93.1 and Python 3:

```sh
cargo test -p resharding-cutover
cargo build -p resharding-cutover --release
python3 topics/141-resharding-cutover/experiment/oracle.py target/release/resharding-cutover
python3 topics/141-resharding-cutover/experiment/durable.py
```

The oracle checks 299,152 histories and 4,199,936 response/state fields.
It includes all length-five traces over twelve events, all 40,320 permutations
of eight core events, and 10,000 seeded length-24 traces. Its receipt ledger
recomputes balances and original responses independently of the Rust mutation
implementation. This finite exploration establishes the tested cases only.

The SQLite example uses two database files and nine process exits around
snapshot, fencing, replay, and activation commits. Each restarted migration
finishes at balance 110. Replaying operation `b` returns its original 103;
operation `d` then produces 114. Repeating cutover preserves 114.

A pipe-controlled delayed request checks admission before cutover and resumes
after target activation. The transactional guard rejects it: source/target
remain 100/100. An intentional split check applies 1,000 to the old source,
leaving 1,100/100. This is a correctness counterexample.

## Contract and scope

The model provides one irreversible source-to-target transfer, one account,
atomic operations, authentic source records, unique operation IDs with stable
payloads, and retained receipts. An owned Rust value supplies serialization
in the model. SQLite `BEGIN IMMEDIATE` serializes the fence and write at the
source; target effects, receipts, and replay cursor commit in one transaction.
A durable source fence remains closed throughout recovery. The target's active
bit represents its serving authority. Client routing is represented by explicit
epoch arguments and the delayed old-route request.

Production systems also need replicated authority, source failover that
preserves the fence, migration identity, bounded retention, authenticated log
transport, schema/index checks, delete handling, reader lifetime rules, and
cross-range transaction semantics. This example measures process-exit recovery
with SQLite on one host. Power failure, network partitions, separate-machine
replication, production database throughput, and distributed coordinator
failover require additional experiments. The account model has no read API.

## Costs and selection

Pausing for the whole copy is suitable when its downtime is acceptable.
Snapshot plus ordered replay keeps the source writable during copying and pays
for log retention, target replay, deduplication state, and a final fenced pause.
Forwarding adds a hop and still requires authority enforcement at the recipient.
Dual writing requires explicit ordering, partial-failure repair, and cutover
verification.

Under constant rates, a backlog L drains in L/(mu-lambda) while writes arrive,
provided replay capacity mu exceeds arrival rate lambda. After fencing, the
same backlog takes L/mu, plus persistence and activation work. These formulas
are workload assumptions. This topic reports correctness observations; it
makes no performance ranking or production latency claim.

See [results](RESULTS.md) for committed-source runs and [sources](SOURCES.md)
for the protocol references. The full lesson is retained outside this compact
implementation repository.
