# Round 1, 2026-12-30

Ran `sh examples/verify.sh` from an archive of this topic at
`889fbea6c2b226e566dbf931dff504d370b4f9e7`. One correctness pass per build,
Rust 2024 with `-C opt-level=0` and `-C opt-level=3`.

| Machine | OS | rustc | Tests and enumeration at each level |
| --- | --- | --- | --- |
| Apple M5 Pro arm64 | macOS 26.7.4 | 1.99.0 | 3 passed, 900 histories |
| aarch64 | Linux 6.12.120 | 1.98.1 | 3 passed, 900 histories |
| Xeon Platinum 8488C x86-64 | Linux 6.12.120 | 1.99.0 | 3 passed, 900 histories |

The oracle lists the four legal stream partitions of `JOB` and one legal
packet. For each reachable prefix it tries nine byte strings, zero through
four descriptors and all four flag pairs. That gives 180 inputs at each
of five histories, including the empty start for each transport. Exactly
five jobs completed. Each tracked handle dropped once, including those
held by abandoned prefixes.

Both Linux systems ran the socket probes with Python 3.9.25. They returned
identical results across 12 cases. One integer used 20 bytes with
`CMSG_LEN` and 24 with `CMSG_SPACE`. With a 20-byte control buffer,
`recvmsg` returned the whole tag, one descriptor and `MSG_CTRUNC`. With
three payload bytes and adequate control space, sending `JOB!` returned
`JOB`, three descriptors and `MSG_TRUNC`. A one-byte stream read received
all three descriptors. Every received descriptor had close-on-exec set.

The sender closed its original writers after sending. Empty nonblocking
pipes reported a live writer for exactly the delivered subset after receipt.
Every reader reached EOF after cleanup. This checks the kernel references
independently of the Rust state machine. These single-process socket pairs
test a controlled protocol. They measure neither throughput nor latency.
