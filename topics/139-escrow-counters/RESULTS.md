# Escrow results

All three hosts passed the committed-source checks on 2026-12-15. Every host
compared 262,144 histories with the independent per-unit oracle, covering
1,048,576 output fields. Five Rust tests, one doctest, twelve SQLite process
exits, twelve delivery orders, and request-retry/payload checks passed per host.

## Source and environment

The evidence logs identify source commit
`2e3dc56ecc16e3f109fa29d60e70b8483687f7e1`. Its topic archive SHA256 is
`cac9ca602ce1d9acb7357ab9c4ea7509db9d3571fda3a5d75642dc16c611324f`.
Both Linux runners verified that hash and embedded commit before execution.
Publication adds these results and logs; executable files remain identical.

| Host | OS / architecture | Python / SQLite | Rust |
|---|---|---|---|
| Local | macOS 26.7.4, arm64 | 3.13.16 / 3.54.0 | 1.93.1 |
| dev-dsk-ahrav-2b-7dc7bd93.us-west-2.amazon.com | Amazon Linux 2023, aarch64, CPU part 0xd40 | 3.9.25 / 3.40.0 | 1.93.1 |
| xxl, resolving to dev-dsk-ahrav-2c-32182091.us-west-2.amazon.com | Amazon Linux 2023, x86_64, Xeon Platinum 8488C | 3.9.25 / 3.40.0 | 1.93.1 |

`run.sh` uses direct rustc/rustdoc compilation with edition 2024 and default
debug settings. SQLite uses separate owner files on local storage, DELETE
journaling, and synchronous=FULL. There is one complete deterministic replay
per host for the recorded source. All results are correctness observations.

## Observations

| Check | Observed result on every host |
|---|---|
| Rust aggregate counters versus independently tracked units | All 262,144 histories match |
| Committed transfer of three, duplicated snapshot, one later sale | A has two rights, B has one, merged stock is three |
| Two concurrent requests, one right, atomic admission | One accepted, remaining rights zero |
| Both callers read availability before independent updates | Two accepted, remaining rights minus one |
| Sender exit after begin, counter update, receipt insert, or commit | Pre-commit updates roll back; committed updates and receipts survive |
| Receiver exit before or after incoming-counter commit | Replaying the same cumulative value leaves exactly two rights |
| Publish a transfer before donor commit, then exit donor | Four spendable rights from supply two |
| Two active copies of one writer with supply one | Two sales accepted; maximum merge records one |
| Demand eight at A and two at B with allocation 6/4 | Eight accepted during partition; delivered transfer permits ten |

The donor and receiver process-exit tests cover eight and three boundaries.
The early-publication control adds the twelfth exit. Request replay retains
one durable effect and outcome; reusing its identity with a different payload
raises an error. Twelve unique permutations of cumulative values 0, 1, 2, 2
leave incoming rights at two. Stale messages following a sale preserve spend.

## Scope and reproducibility

```sh
sh run.sh
```

Read [macOS](evidence/macos.log), [Linux ARM](evidence/linux-arm.log), and
[Linux x86](evidence/linux-x86.log) for tool versions and exact observations.

The finite model has two owners, three initial units, six operations per
history, and trusted full snapshots. The SQLite experiment has bounded small
amounts and intact local storage across process exits. It demonstrates the
transaction boundary; it does not implement a replicated owner service.

Permanent storage loss, concurrent owner replacement, WAN transport, refund
and restock protocols, multi-item orders, and hardware power failure remain
outside these experiments. Throughput, latency variability, and production
performance winners were not measured. The partition comparison counts
successful operations under a declared allocation and demand.

All six local workspace checks passed: formatting, Clippy with warnings denied,
635 tests, 188 doctests, benchmark compilation, and documentation with warnings
denied. The first attempt failed while extracting a dependency into the
read-only shared Cargo cache. A task-local writable Cargo cache allowed the
complete validation to pass. Original failure logs remain in retained outputs.
