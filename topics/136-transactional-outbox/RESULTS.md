# Topic 136 results

A lost publish reply produced two stored records for one grant. After
the first consumer committed and exited, the broker delivered the first
record again. All three deliveries together added seven points.

Each host ran the four histories once on December 12, 2026 with source
`a39761dcba25fcb8aebabcbf03a90e79dffa16be`. Each row starts with a fresh
stream, one committed order, one subscriber and a zero balance. In every
row the consumer exits after its first commit and before acknowledgment.

| Relay history | Stored records | Deliveries including retries | Final points |
|---|---:|---:|---:|
| Reopen before first send | 1 | 2 | 7 |
| Discard publish reply, retry | 2 | 3 | 7 |
| Receive confirmation, reopen before recording it | 2 | 3 | 7 |
| Discard reply, retry with the same broker ID inside 120 seconds | 1 | 2 | 7 |

All hosts observed the same counts. The two-record histories delivered
stream sequences 1, 2, 1. The first and last deliveries share a stream
position. The first and second share only the business identity. Deduplicating
by stream position would still credit twice. The check derives the expected
balance from committed orders at seven points each.

Each host also passed eight SQLite writer exits. Five interrupt statements
before commit. Three occur after commit. Reopening both files checks the
order, pending flag, receipt and balance before replay. The Rust test checks
all 4,096 six-delivery histories of two IDs and two amounts against a scan
of first occurrences (24,576 prefixes). Overflow leaves the account unchanged.

| Host | Python | SQLite | rustc |
|---|---|---|---|
| Apple arm64 macOS | 3.13.16 | 3.54.0 | 1.99.0 |
| Linux aarch64 CPU part 0xd40 | 3.9.25 | 3.40.0 | 1.98.1 |
| Linux x86-64 Xeon Platinum 8488C | 3.9.25 | 3.40.0 | 1.99.0 |

The [commands](README.md) use NATS Server 2.15.3 and nats-py 2.17.0.
The cross-host Rust checks use `rustc --edition=2024 --test src/lib.rs`
and rustdoc with warnings denied. The server stays up throughout. A reply
address with no listener simulates acknowledgment loss. Reopening the
source database discards relay progress. Consumer and SQLite writer exits
are actual process exits. These counts test correctness on one node.
