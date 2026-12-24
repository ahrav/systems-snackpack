# Short write checks, December 24, 2026

Each host ran the same Rust 1.93.1 sources with `--edition 2024`, once with
`-C opt-level=0` and once with `-C opt-level=3`. Each build passed five tests
and printed the expected two counts in the example. The doctest passed on
each host. These are correctness checks. Socket capacity and scheduling can
change the counts.

| Host | System | Short writes per run | WouldBlock per run |
| --- | --- | ---: | ---: |
| Apple M5 Pro | macOS 26.7.4 arm64 | 512 | 512 |
| c7g.16xlarge, Arm part 0xd40 | Amazon Linux 2023, 6.12.120-145.219 aarch64 | 19 | 19 |
| Xeon Platinum 8488C | Amazon Linux 2023, 6.12.120-145.220 x86-64 | 19 | 19 |

## Oracle

Three ordered cuts at byte boundaries divide `4:RUST,` into four slices.
Allowing equal cuts yields 120 layouts, including empty slices. Each of six
internal gaps can end a successful write. That gives 64 schedules per layout
and 7,680 traces per build. A fixed-size destination limits each successful
write. Before each success the test injects Interrupted and WouldBlock. It
compares the output and pending bytes with two ranges of the original flat
array. The expected ranges use the scheduled boundary, independent of the
reported count and descriptor arithmetic.

Separate tests cover zero progress, empty input, a broken pipe, a 16-slice
batch limit and an invalid writer count beyond the offered batch.

## Socket check

A nonblocking Unix stream sends an eight-byte length field, 4 MiB of bytes
cycling from 0 through 250, and a comma. The receiver waits until the sender
blocks, reads the accepted prefix and lets the sender resume. After the sender
closes, the receiver verifies all 4,194,313 bytes and checks for EOF to catch
extra data. Both optimization levels gave the counts above. This local test
exercises backpressure. TCP delivery, epoll wakeups, reconnects and concurrent
writers remain outside its scope.
