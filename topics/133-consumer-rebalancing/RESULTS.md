# Inventory after reassignment

All three hosts produced guarded stock 15 and unguarded stock 20 from an initial 10 and one five-unit record. Both subscribers received offset 40. The former owner's Java client raised `CommitFailedException` when asked to commit 40 after B committed 41. An independent Kafka Admin read returned 41.

| Host | Rust | Java 21 build | SQLite | Classic generations | Broker next | Guarded / unguarded |
|---|---|---|---|---|---:|---:|
| macOS arm64, Darwin 25.6.0 | 1.93.1 | 21.0.12.1 | 3.54.0 | 1 to 2 | 41 | 15 / 20 |
| Linux aarch64, kernel 6.12.115 | 1.98.1 | 21.0.13.1 | 3.40.0 | 1 to 2 | 41 | 15 / 20 |
| Linux x86-64, kernel 6.12.116 | 1.99.0 | 21.0.13.1 | 3.40.0 | 1 to 2 | 41 | 15 / 20 |

Each row used the same committed topic archive from `44bd293fb6b4de4fbf9c3fd3d4523eed97cbbea4`. Archive SHA-256 was `d3538fd7cb45ca4bce3d43d1d7c4f424d1c426cc2cfc2752be42c69235c68446`. The Linux runners checked their received bytes against this digest.

## What the checks establish

- The Kafka 4.1.0 test uses a fresh single-node KRaft broker, one partition, dynamic members, the classic protocol and disabled auto-commit. A's four-second poll interval expires while its record is held. B reads from A's explicit position 40. Each policy sees the same two callbacks. Each SQLite command runs in a separate process against the same temporary file. The test checks the client-visible exception and final stored offset. It does not distinguish a client-side membership check from a wire-level broker response.
- The SQLite oracle checked all 2,520 distinct permutations of seven events, including a repeated delivery and a delayed old grant. At all 17,640 prefixes it compared the affected-row decision and the persisted values with a history-based specification. The specification filters callbacks by owner, then looks for the ordered input records as a subsequence. It also checks the unconditional-write control.
- The Rust test tried all 7,776 five-callback histories over three sparse offsets and two grants. After each callback, an independent delivery list supplied the expected restart position. Both unit tests and the doctest passed on each host.

The experiment checks correctness for a single partition with a supplied sink grant and serialized SQLite updates. Kafka and the sink transfer ownership in separate steps. The tests do not measure throughput, reassignment latency, replication failures or a production grant issuer.
