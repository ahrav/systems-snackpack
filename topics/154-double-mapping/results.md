# Wrapped input on January 1, 2027

The three methods had no clear overall winner. With one wrap in 64 reads,
the medians on the Xeon differed by less than 8 ns per read. When every
read wrapped, both direct input and copying beat vectored input on the
Mac and Xeon under the rule below. Direct input and copying remained
unresolved against each other. Arm Linux showed high variability.

## Correctness

Source commit `9d8052878331ef76cba6f5ee904a9f3e81951a79`.
The archive of its topic tree has SHA-256
`00171b630ae20af0af72e954b7e4ac44fdf998d76e0245ff0f7ea1b468853ed4`.
Every host passed these checks at optimization levels 0 and 3.

- Three Rust tests. Five capacities times five choices at each of eight
  steps gave 1,953,125 histories per build. A separate `VecDeque` checked
  occupied bytes, ordering and actual progress after every step.
- The C probe checked 65,536 alias pairs in both directions, plus three
  methods, five starts and nine available lengths. All 135 reads matched
  the byte-at-a-time modulo model across the whole ring, including EOF
  and short reads. The pipe returned all eight bytes.

## Workload

Run `sh examples/verify.sh bench`. On Linux prefix with `taskset -c 6`.
The 64 KiB destination uses one shared mapping for vector and copy, two
for direct input. The source is a separate 8 MiB temporary file. One warm
pass precedes 8,192 timed, sequential 1,024-byte reads. The producer can
reuse the whole ring after each read. Setup, warmup, checking and cleanup
fall outside the monotonic clock interval. Any short timed read fails the
trial. Each pass checks the last complete ring or the last forced record.

- Aligned starts at zero and rotates by 1,024. Every method calls read.
- Stream starts three bytes before the boundary and rotates by 1,024.
  Exactly 128 reads wrap.
- Wrap resets every start to three bytes before the boundary. This is a
  stress test. Direct reads across both mappings. Vector uses readv with
  two spans. Copy reads into temporary storage and copies both pieces.
  Vector and copy take those paths only on a wrap.

Twelve blocks per host and workload use every method order twice, shuffled
with seed 154. Each block also inserts two fresh direct runs together at a
random position to check order effects. All five runs use separate processes.
A winner must take at least 5% less time than each other method in at least
10 of 12 paired blocks per opponent. The same threshold in either direction
on identical controls invalidates that workload. All controls passed.
The rule describes these samples. It cannot establish equivalence.

## Median ns per read with first and third quartiles

| Host | Pattern | Direct | Vector | Copy |
|---|---|---:|---:|---:|
| Mac | aligned | 332.6 (318.3, 337.8) | 335.8 (322.5, 343.7) | 334.6 (322.5, 345.0) |
| Mac | stream | 338.3 (322.1, 343.5) | 342.8 (326.4, 362.9) | 331.5 (324.7, 334.4) |
| Mac | wrap | 331.5 (328.5, 333.8) | 433.3 (429.5, 443.3) | 341.1 (334.7, 346.4) |
| Linux Arm | aligned | 955.1 (947.3, 1259.6) | 958.9 (950.7, 2151.1) | 943.7 (928.4, 959.4) |
| Linux Arm | stream | 956.1 (936.7, 2144.2) | 961.5 (930.4, 2134.6) | 959.6 (935.7, 2163.4) |
| Linux Arm | wrap | 1550.9 (940.8, 2153.1) | 1582.2 (976.6, 2184.2) | 998.4 (983.1, 2176.5) |
| Xeon | aligned | 603.0 (599.1, 607.0) | 604.0 (600.1, 607.9) | 600.8 (596.6, 605.9) |
| Xeon | stream | 618.0 (613.2, 624.1) | 625.8 (620.2, 632.2) | 618.6 (612.0, 621.3) |
| Xeon | wrap | 615.2 (613.9, 616.9) | 672.7 (667.1, 673.8) | 625.2 (619.5, 630.8) |

Mac used Apple M5 Pro, macOS 26.7.4, 16 KiB pages, Apple Clang 21.0.0,
rustc 1.99.0 and default scheduling. Linux used Arm CPU part 0xd40
with rustc 1.98.1 and Intel Xeon Platinum 8488C with rustc 1.99.0.
Both ran Linux 6.12.120-145.220.amzn2023 with 4 KiB pages, GCC 11.5.0
and CPU 6 affinity. C used `-std=c11 -Wall -Wextra -Werror` with
`-O0` and `-O3`. Only `-O3` was timed. Rust used edition 2024.

The experiment measures warm file input. A service also pays for parsing,
queue synchronization, memory pressure and mapping setup. Measure that
path before choosing double mapping for speed. Two spans suffice when
the parser already accepts them. A contiguous-only parser can use a
scratch copy on rare wraps or a second mapping for long-lived rings.
