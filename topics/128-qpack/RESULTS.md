# QPACK bytes and observed waits

With two uses, disabling the table costs the fewest bytes. With eight uses,
limit 4 costs the fewest bytes. Limit 0 with a table costs the fewest bytes
among the eight-use policies that avoid waiting in every order.

| Uses | Table capacity | Risk limit | Sections | Encoder | Feedback | Total bytes | Waiting streams | Orders with a wait |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 0 | 0 | 44 | 0 | 0 | 44 | 0 to 0 | 0/2 |
| 2 | 4096 | 0 | 44 | 23 | 1 | 68 | 0 to 0 | 0/2 |
| 2 | 4096 | 1 | 25 | 23 | 1 | 49 | 0 to 1 | 1/2 |
| 8 | 0 | 0 | 176 | 0 | 0 | 176 | 0 to 0 | 0/120 |
| 8 | 4096 | 0 | 119 | 23 | 4 | 146 | 0 to 0 | 0/120 |
| 8 | 4096 | 1 | 100 | 23 | 4 | 127 | 0 to 1 | 60/120 |
| 8 | 4096 | 2 | 81 | 23 | 5 | 109 | 0 to 2 | 80/120 |
| 8 | 4096 | 3 | 62 | 23 | 6 | 91 | 0 to 3 | 90/120 |
| 8 | 4096 | 4 | 43 | 23 | 7 | 73 | 0 to 4 | 96/120 |

Each trial uses a fresh ls-qpack encoder and decoder via pylsqpack 0.3.23.
After one literal, prepare one or four requests before returning feedback.
Try every ordering of those sections and the insert, including an empty
update event in the disabled-table control. Split the insert before its last
byte and verify that the partial instruction resumes zero streams. For eight
uses, send three more requests after feedback.

The Rust model predicts the identities that wait by intersecting the first
K requests with those delivered before the update. K is the risk limit for
this encoder and field. The Python oracle checks actual decoder exceptions,
the complete resume list, all decoded fields and the post-feedback reuse.
For limit zero with a table, the harness supplies a one-byte Insert Count
Increment after the insert. The binding exposes section acknowledgments
but lacks a standalone increment API.

Each host matched 726 schedules and passed both Rust tests. Byte counts
were constant across orders and hosts. Encoder bytes include a three-byte
capacity update and a 20-byte insert. Feedback includes the synthetic
increment where applicable. Totals cover QPACK payloads in both directions.
HTTP/3 framing, stream identifiers outside QPACK, SETTINGS and QUIC packet
overhead are excluded.

These are enumerated event orders. Their frequencies give no estimate of
network probabilities or elapsed latency. Results depend on this field,
reuse pattern, feedback schedule and encoder version.

| CPU | OS | rustc | Python |
|---|---|---|---|
| Apple M5 Pro | macOS 26.7.3 | 1.99.0 | 3.13.16 |
| Arm implementer 0x41 part 0xd40 | Amazon Linux 2023, 6.12.115-140.210 | 1.98.1 | 3.11.15 |
| Intel Xeon Platinum 8488C | Amazon Linux 2023, 6.12.115-140.213 | 1.99.0 | 3.11.15 |

Standalone replay used rustc --edition 2024 with default optimization.
Workspace checks use the repository's Rust 1.93.1 pin.
