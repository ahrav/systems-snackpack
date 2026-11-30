# Topic 124 results

Each host ran the same committed Rust ledger and the independent Python event-order oracle. For two preaccepted writes on separate queue pairs, all three hosts returned the same results.

| Host | Platform | Python | Unit tests | Schedules | Reuse decisions |
|---|---|---|---:|---:|---:|
| Local Mac | Darwin 25.6.0 arm64 | 3.13.16 | 3 passed | 5,040 | 35,280 matched |
| dev-dsk-ahrav-2b-7dc7bd93 | Linux 6.12.115-140.210.amzn2023 aarch64 | 3.9.25 | 3 passed | 5,040 | 35,280 matched |
| xxl | Linux 6.12.115-140.213.amzn2023 x86_64 | 3.9.25 | 3 passed | 5,040 | 35,280 matched |

Rust 1.93.1, edition 2024, default debug settings. The oracle permutes two success events, admission closure, local completion, a stale release and two attempts at a current release. It repeats the schedules with the first queue reporting failure. It derives the earliest valid reuse index directly from the event positions. The Rust ledger instead removes outstanding work by queue and request ID. The short example yielded 0000001 everywhere. Only its second release attempt allowed reuse.

This is a correctness model for one cooperative writer on a live connection. The simulation treats issuing and delivering a valid release as one step. It exercises neither real DMA nor provider teardown. Both Linux machines lacked /sys/class/infiniband. Device ordering, registration latency, throughput and recovery from peer loss were unmeasured.

Initial source revision 5c3773341aea100495e4981e69a88c06833f953a. Initial scoped Git archive SHA-256 61927ae3e3d18b26ec8ed6f849a5ca4cdb8ff2686672aa516e74e5ab95c18c77. The separate final run logs contain the tested publication revision and its scoped archive digest.

## Skill coverage

At plugin source 699bb344c1bbd751a985a9be6d71e779b86deefb, zero-copy-buffer-lifecycle covers per-operation identity, completion obligations, remote key authority and quarantine. Its refcount-and-drain reference distinguishes local completion from remote window invalidation. Case 4 checks device-write ownership and failure status. The dma-region-bringup-and-integrity sibling owns registration and mapping teardown. The lesson fits those boundaries. No skill change or evaluator run was needed for Topic 124.
