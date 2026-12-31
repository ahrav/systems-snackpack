# Response storage and flow control

With one stalled stream, limiting each stream to two of three slots let
B finish all 1,000 offers. A shared limit let A fill the connection.
When only A had work, sharing all three slots let A finish 50% more chunks.

## Controlled counts

Each run has 1,000 ticks. Each tick offers independent 16 KiB chunks.
B drains at the end of every tick. A drains as shown. A refused offer
produces zero bytes and counts as a missed opportunity. The harness drops
remaining handles after the run and checks for zero outstanding charges.
A real application must pause and resume a required response in order.

| Offers per tick | A drains | Two per stream, A / B | Three per stream, A / B |
|---|---|---:|---:|
| Three A then one B | Never | 0 / 1,000 | 0 / 0 |
| Three A | Every tick | 2,000 / 0 | 3,000 / 0 |
| Two A then one B | Every tick | 2,000 / 1,000 | 2,000 / 1,000 |
| Three A with B inserted | Every fourth tick | 500 / 1,000 | 747 / 247 |

The last row gives separate medians across nine orders. Seeds 1 through 9
select B's insertion position each tick. Both policies see the same order.
With three slots A completed 743 to 749 chunks and B completed 235 to 279.
With two slots both counts stayed fixed. An independent count uses the first
tick of each four-tick group and the following ticks where B arrived first.

Choose the lower cap to protect B in this two-stream workload. Choose sharing
for a lone producer. The mixed case ties. With more streams, several stalled
producers can fill the pool together. Reserve capacity for any class that
needs guaranteed admission, and schedule its eligible writes.

## Checks and scope

Three tests exercise reset, shared views across connection limits and
rollback during unwinding. A separate oracle lists live owners and counts
them by membership. It checks all sequences of six events from eight choices
under both policies. The choices are four admissions, removing either end,
retaining a one-byte suffix and closing A. The oracle uses four-byte slots.

The nghttp2 probe disables automatic credit updates. A sends 16,383 bytes,
exhausting its window. The connection has 49,152 bytes left, and B delivers
one byte. In a fresh session A sends 65,535 bytes. B delivers zero bytes
until a one-byte connection update. A stays blocked in both cases.

The committed code at `ed60e7d34805216d7191a42cefb60504d45092b3` passed on
Darwin 25.6 arm64 with rustc 1.93.1, Linux 6.12.120 Arm64 with rustc 1.98.1
and Linux 6.12.120 Xeon Platinum 8488C x86-64 with rustc 1.99.0. Each build
passed 524,288 histories. Both Linux hosts ran the C probe with GCC 11.5
and nghttp2 1.59.0. Rust used edition 2024 and optimization levels 0 and 3.
C used C11 at the same levels. All builds agreed on every count.

These are deterministic completions under simulated drain schedules and
observed HTTP/2 frame payloads. They measure neither elapsed throughput nor
process residency. The probe and the Rust pool run separately.
