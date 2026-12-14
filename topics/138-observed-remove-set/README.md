# Observed-remove set tombstone reclamation

Device A saves an article as A1. B and C learn that save. C goes offline.
B removes the article. On rejoin, C can replay A1 or send A1 together
with a concurrent save C1. Only C1 should survive.

![B merges two snapshots. Forgetting A1 revives the old save in both.](rejoin.png)

## Merge complete snapshots

A dot identifies one save by writer and sequence number. A tombstone records
a removed dot. Replace individual tombstones with a version vector when
each writer's counter covers a complete prefix. Keep the live dots. A covered
dot missing from the live set has been removed.

1. Keep dots live on both sides.
2. Keep a dot live on one side only when its sequence exceeds the other
   side's original counter for that writer.
3. Join counters by taking each pair's maximum.

The state of a single dot progresses from unseen to live to removed. The
merge selects the later of the two states. This explains why duplicates,
grouping and order leave the result unchanged. Joining counters before
the live-dot test can drop C1. Partial updates with gaps require extra
metadata or ordered delivery. A writer must preserve its counter across
restart or acquire a fresh identity.

The Rust model retains every live save. It uses one counter per writer
plus one entry per surviving dot. A tombstone log also retains one entry
per removed save until reclamation. For a multi-article set, keep a shared
context with the full live map. Filtering the map down to one article
can misrepresent the state of other articles.

## Retire metadata

A causally stable removal at B means every later delivery there follows
the removal in causal order. Under reliable causal broadcast with fixed
members, one sufficient test is to deliver a marker at B from every other
member. Each sender must broadcast its marker after processing the removal.
A silent member delays this test. A separate acknowledgment can arrive
before a concurrent save.

Snapshot replay needs its own rule. Replacing the last removal evidence
requires excluding every old copy, including delayed messages and backups.
For long offline periods, retain the vector. To bound writer churn,
reconcile accepted edits, install a snapshot under a fresh generation,
reject older generations on every input and restore path, then resync
retired devices. A device can lose unsent edits at this boundary.

## Run

From this directory, use Rust 1.93.1 or later and Python 3.9 or later with
SQLite and assertions enabled. The shell script compiles directly with
rustc and rustdoc. It also runs the three Python checks.

```sh
sh run.sh
```

The Rust tests compare the full live set and counters against an independent
log of all adds and cancellations. The Python checks replay the two snapshots,
interrupt a SQLite conversion and enumerate delivery orders.
[Results and scope](RESULTS.md) include the expected output.

## Sources

- [Bieniusa et al., figures 2 and 3](https://arxiv.org/pdf/1210.3368#page=7) define observed removal and prefix compression. The model omits repeated-save coalescing.
- [Almeida et al., §8.3](https://arxiv.org/pdf/1603.01529#page=25) describe gaps in partial histories.
- [Baquero et al., §5.2](https://arxiv.org/pdf/1710.04469#page=9) define causal stability at a recipient.
- [Akka Distributed Data](https://doc.akka.io/libraries/akka-core/current/typed/distributed-data.html#durable-data) describes stale durable data after pruning markers expire.
