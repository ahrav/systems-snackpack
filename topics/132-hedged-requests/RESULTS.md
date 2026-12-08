# Hedged read measurements

With independent slowdowns, the 8 ms hedge with prompt cancellation met the 20 ms p99 target and 1.10-attempt budget on every host. It used the least worker time among qualifying policies in every block. Immediate duplication produced the lowest p99 and required two attempts per read. With shared slowdowns, every policy missed the target. A single attempt used the least worker time in every block.

## Independent slowdowns

| Host | Policy | Attempts/read¹ | p99 latency, ms | Worker-ms/success |
|---|---|---:|---:|---:|
| Apple M5 Pro | Single | 1 | 44.58 (44.41–44.69) | 6.75 (6.71–6.79) |
| Apple M5 Pro | Immediate | 2 | 5.24 (5.24–5.26) | 9.81 (9.77–9.89) |
| Apple M5 Pro | 8 ms, prompt stop | 1.05 | 15.20 (15.06–15.25) | 5.68 (5.65–5.72) |
| Apple M5 Pro | 8 ms, 12 ms stop lag | 1.05 | 15.22 (15.16–15.24) | 6.36 (6.34–6.39) |
| Linux ARM64 | Single | 1 | 40.10 (40.10–40.11) | 5.87 (5.87–5.87) |
| Linux ARM64 | Immediate | 2 | 4.14 (4.13–4.15) | 8.32 (8.32–8.32) |
| Linux ARM64 | 8 ms, prompt stop | 1.05 | 12.16 (12.16–12.17) | 4.81 (4.81–4.82) |
| Linux ARM64 | 8 ms, 12 ms stop lag | 1.05 | 12.16 (12.16–12.18) | 5.41 (5.41–5.41) |
| Linux x86-64 | Single | 1 | 40.26 (40.21–40.38) | 5.90 (5.88–5.93) |
| Linux x86-64 | Immediate | 2 | 4.27 (4.24–4.28) | 8.38 (8.38–8.39) |
| Linux x86-64 | 8 ms, prompt stop | 1.05 | 12.31 (12.29–12.33) | 4.85 (4.84–4.86) |
| Linux x86-64 | 8 ms, 12 ms stop lag | 1.05 | 12.31 (12.30–12.34) | 5.44 (5.44–5.46) |

## Shared slowdowns

| Host | Policy | Attempts/read¹ | p99 latency, ms | Worker-ms/success |
|---|---|---:|---:|---:|
| Apple M5 Pro | Single | 1 | 44.42 (44.07–44.87) | 6.71 (6.67–6.74) |
| Apple M5 Pro | Immediate | 2 | 44.19 (43.36–44.58) | 13.35 (13.28–13.39) |
| Apple M5 Pro | 8 ms, prompt stop | 1.05 | 44.18 (44.10–45.15) | 8.40 (8.36–8.44) |
| Apple M5 Pro | 8 ms, 12 ms stop lag | 1.05 | 44.58 (44.23–44.89) | 8.78 (8.76–8.80) |
| Linux ARM64 | Single | 1 | 40.10 (40.10–40.11) | 5.87 (5.87–5.87) |
| Linux ARM64 | Immediate | 2 | 40.13 (40.12–40.14) | 11.74 (11.74–11.74) |
| Linux ARM64 | 8 ms, prompt stop | 1.05 | 40.11 (40.10–40.12) | 7.47 (7.47–7.47) |
| Linux ARM64 | 8 ms, 12 ms stop lag | 1.05 | 40.12 (40.11–40.12) | 7.87 (7.87–7.87) |
| Linux x86-64 | Single | 1 | 40.25 (40.23–40.27) | 5.90 (5.89–5.90) |
| Linux x86-64 | Immediate | 2 | 40.30 (40.28–40.30) | 11.80 (11.79–11.81) |
| Linux x86-64 | 8 ms, prompt stop | 1.05–1.052 | 40.23 (40.22–40.53) | 7.50 (7.49–7.60) |
| Linux x86-64 | 8 ms, 12 ms stop lag | 1.05 | 40.25 (40.23–40.30) | 7.90 (7.90–7.92) |

¹ Attempts/read shows the range across blocks. Other cells show the median of four process values, with their minimum and maximum in parentheses. Each process handled 400 successful logical reads. p99 is the 396th ordered completion time per process. Each work value divides total occupied worker time by 400.

## Conditions and checks

Measured executable source commit `0fc984a3f551cc88c191088fb010fec9a119bbf8`. Python ran with its default settings. The Rust unit test binary used `rustc --edition=2024 -O --test`. The model matched the tick oracle on all 30,758 schedules per host. A separate large-input test and the public example passed. The summary checked the order and joint distribution of every request, the attempt count and winner identity.

- Apple M5 Pro, macOS Darwin 25.6.0, arm64, Python 3.13.16, rustc 1.99.0.
- Linux ARM64, CPU implementer 0x41 part 0xd40, Linux 6.12.115-140.213.amzn2023, Python 3.9.25, rustc 1.98.1.
- Linux x86-64, Intel Xeon Platinum 8488C, Linux 6.12.116-143.222.amzn2023, Python 3.9.25, rustc 1.99.0.

The four policies see identical duration pairs within each block. Each uses a fresh process, a warmed two-thread pool and a monotonic clock. Worker occupancy runs from handler entry to handler exit, including any wait after cancellation. Client latency includes executor dispatch and result delivery. A worker finishes naturally if that happens before its configured cancellation lag elapses. The primary-alone workload supplies an unhedged control in every block.

The service and cancellation delays are injected. The recorded times include host scheduling. This is a serial, closed-loop experiment with one logical read in flight. It measures worker occupancy and first-valid-reply latency under those conditions. Production queue feedback, transport cost, CPU demand and downstream I/O require separate measurements at representative offered load.
