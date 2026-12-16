# Escrow counters for bounded inventory

Allocate six spending rights to A and four to B. Each owner can accept sales
within its allocation during a partition. After A sells six, its next request
needs a transfer even when B still has stock.

![A transfer removes donor rights before delivery makes them spendable at A.](rights.png)

## Account for each right

The fixed-supply model has two owners. `sent[i]` records cumulative transfers
from owner `i` to the other owner. `spent[i]` records accepted sales at `i`.
Only that owner advances those components. Its available rights are:

```text
initial[i] + sent[other] - sent[i] - spent[i]
```

Spend and transfer check this quantity and update the counter atomically.
Full snapshots merge by componentwise maximum. Sending the same snapshot twice
preserves the same transfer amount. An older snapshot cannot roll back spending.
Before delivery, transferred rights are unavailable at both owners.

Spendable rights, rights in transit, and accepted sales sum to initial supply.
Admission keeps each available balance nonnegative. This argument requires one
serialized writer per owner, trusted compatible snapshots, and durable counters.
A cloned owner can acknowledge two sales while maximum merge records one.
Snapshot replay and client-request retry need separate handling.

`Replica` is an in-memory model. The caller must enforce inventory identity,
snapshot authentication, writer exclusivity, and persistence before success or
publication. Counters use `u64`; availability uses `u128`. Overflow returns an
error without mutation. Production counter retirement requires a separate
protocol that prevents stale state from restoring rights.

## Execute the checks

Use Rust 1.93.1 and Python 3.9 or later with SQLite and assertions enabled:

```sh
sh run.sh
```

The runner compiles directly with `rustc` and `rustdoc`. It runs five unit
tests, one doctest, the example, an independent oracle, and SQLite experiments.
`oracle.py` compares all 262,144 six-step histories over eight actions: spend,
transfer, snapshot capture, and snapshot delivery at either owner. It tracks
three individually versioned units and their owners. The Rust implementation
tracks aggregate counters. Each history compares the admission bitmask, both
local balances, and merged remaining stock. Stored snapshots permit delay,
repetition, and replacement by a newer snapshot. The model has fixed membership
and unit-sized operations.

`durable.py` uses separate SQLite files for two owners. Each local mutation
commits its counters and request outcome in one `BEGIN IMMEDIATE` transaction.
A repeated request returns its stored outcome. A changed payload is rejected.
A refused request remains refused on replay; a later attempt needs a new intent.
Incoming cumulative transfers use maximum merge. Twelve child-process exits
cover sender, receiver, and unsafe early-publication boundaries. Two-process
races check the local admission transaction and reproduce the split-check bug.
The experiment uses `synchronous=FULL` and DELETE journaling on local storage.

## Selection and limits

With demand eight at A and two at B, allocation 6/4 admits eight during a
partition. Delivering two unused B rights lets all ten succeed. This is an
operation-count result. Throughput and latency require a workload benchmark.

A central conditional decrement simplifies allocation but makes each sale
depend on its authority. Fixed quotas keep local admission simple and strand
capacity under skew. Transfers recover that capacity when communication works.
Local exhaustion supports a local-capacity response; globally sold-out semantics
require separate knowledge of all owners' current state.

The general full transfer matrix needs O(N squared) counters per inventory item.
Admission reads O(N) counters; a full merge visits O(N squared). Refunds,
restocking, multi-item atomicity, authority transfer, and permanent storage loss
need additional invariants and protocols. Reclaiming rights after a timeout can
conflict with an owner that continues spending.

[Results and experiment boundaries](RESULTS.md) distinguish observed behavior
from production durability and performance claims.

## Sources

- [Balegas et al., Figure 2 and Section III](https://arxiv.org/pdf/1503.09052): bounded-counter construction, asynchronous transfer, and recovery premises.
- [Bailis et al.](https://arxiv.org/abs/1402.2237): invariant preservation under independently committed transactions and merge.
- [SQLite transactions](https://www.sqlite.org/lang_transaction.html): write serialization and immediate transactions.
- [SQLite atomic commit](https://www.sqlite.org/atomiccommit.html): commit recovery and storage assumptions.
