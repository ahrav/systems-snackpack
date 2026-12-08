# Quote cancellation and worker release

All three hosts returned the 60 ms offer and released the modeled worker at t=89. Each matched 23,329 schedules against a separate tick-by-tick oracle and passed three Rust tests. Each live gRPC process also checked a returned quote, a child deadline expiring during work, abandonment during gateway queueing and a request too short to cover the reply reserve.

## Measured time from caller cancellation to worker release

Values are milliseconds. Each cell gives the median of six process medians, followed by their range. A block pairs one fresh process per policy on the same host. Within each process, the client cancelled four quotes after requested waits of 0, 2, 4 and 6 ms from confirmed price-handler entry. Odd and even blocks reverse policy and phase order. The timer starts immediately before client cancellation. It ends in the price handler's cleanup path.

| Host | Wake on callback, ms | Poll every 8 ms, ms | Blocks with faster wake |
|---|---:|---:|---:|
| mac | 0.309 (0.263 to 0.322) | 6.400 (5.715 to 7.407) | 6/6 |
| arm | 0.427 (0.401 to 0.525) | 4.997 (4.996 to 4.999) | 6/6 |
| x86 | 0.863 (0.707 to 1.099) | 7.021 (4.979 to 7.297) | 6/6 |

Callback wakeup released the worker sooner in every paired block. The measurement includes transport, scheduling and the application wait. The controlled input is the requested poll interval. Scheduler delays can push elapsed time beyond 8 ms. The event policy also avoids periodic wakeups while price waits, but the experiment measures release latency only.

Each process uses two TCP loopback channels and two gRPC servers in one Python process. The client waits for the leaf to start before cancelling. The measured leaf is idle, so a callback can wake it. The result applies to an interruptible wait. CPU work requires checkpoints, and a blocking database operation needs a driver-specific stop mechanism. External network delay, CPU cost, service throughput and durable writes fall outside this experiment. Hosts used normal scheduling without pinning or load isolation.

| Host | CPU | OS | Python | rustc |
|---|---|---|---|---|
| mac | Apple M5 Pro, arm64 | Darwin 25.6.0 | 3.13.16 | 1.99.0 |
| arm | ARM implementer 0x41, part 0xd40 | Linux 6.12.115-140.213.amzn2023.aarch64 | 3.9.25 | 1.98.1 |
| x86 | Intel Xeon Platinum 8488C | Linux 6.12.116-143.222.amzn2023.x86_64 | 3.9.25 | 1.99.0 |

All used grpcio 1.76.0. Rust used edition 2024 and `-O`. Source commit `e0ce06837ada77b935e6c273dc0069414e3d89ff` produced the measured topic archive, SHA-256 `6c0b6bbdefc6bc17f6b85396708996471543ad1ba6f3b6ed6ca82d489791c2a0`. [Raw phase and timing samples](samples.csv)
