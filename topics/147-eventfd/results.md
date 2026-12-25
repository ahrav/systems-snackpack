# Wakeup checks, December 25, 2026

All hosts ran the same topic sources from commit
`c87b5a91199cf306ad1ebd5ae5617d1e682b7ff7`. Each used Rust 1.93.1,
`--edition 2024`, one test run and one example run at each of
`-C opt-level=0` and `-C opt-level=3`. One doctest passed per host.

| CPU | Operating system | Tests per build | Ledger schedules per build |
| --- | --- | ---: | ---: |
| Apple M5 Pro | macOS 26.7.4 arm64 | 5 | 24,576 |
| Arm part 0xd40 | Amazon Linux 2023, 6.12.120-145.219 aarch64 | 6 | 24,576 |
| Xeon Platinum 8488C | Amazon Linux 2023, 6.12.120-145.220 x86-64 | 6 | 24,576 |

## Independent check

Four turns each allow a submission before the read, between the read and
queue access, and after queue access. Each of those twelve slots can be
empty or occupied. The test runs all 4,096 patterns for budgets of one,
two and three with both policies. The oracle appends submitted IDs to a
flat list and advances an index by the expected batch length. It checks
order, delivery, local continuation and eventual exhaustion after input
stops. The oracle uses no wake counts to select jobs.

The burst test submitted 100 jobs before the first read. The simulated
write callback ran 100 times for every-job signaling and once for
empty-to-nonempty signaling. Both returned batches of 64 and 36.
Additional tests covered delayed notification, interruptions and hard
errors. These are operation counts and correctness checks. The workload
does not measure throughput, scheduling delay or arbitrary thread orderings.

## Linux observations

The Rust test used a real eventfd. Another thread posted B after the read
and joined before the queue check. The first read returned one for the
batch A, B. A second read returned one for an empty batch. After a write
of 18,446,744,073,709,551,614, a unit write returned WouldBlock. C still
ran on the pending wake, and an empty read returned WouldBlock.

Each Linux host ran the Python 3.11.15 example once. Both printed the
same rows with a real level-triggered epoll instance.

```text
queue 2 ['A'] ['B'] False
counter 1 ['A', 'B'] [] True
```

The final boolean records immediate readability. The program forces the
order in one thread and checks readiness without sleeping. macOS ran the
portable checks only.
