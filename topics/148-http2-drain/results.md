# Drain checks, December 26, 2026

Each machine ran the topic from `75a4bbd635e2ef05e8563186d3fb1185d6faa11e`.
Rust 1.93.1 used edition 2024 and one test thread. Each build ran five
tests and the order example once at each optimization level, 0 and 3.
Each machine also passed the doctest and reproduced the six Python rows.

| CPU | OS | Traces per Rust build | Decisions per build |
| --- | --- | ---: | ---: |
| Apple M5 Pro | macOS 26.7.4 arm64 | 2,187 | 13,122 |
| Arm part 0xd40 | Amazon Linux 2023, 6.12.120-145.219 aarch64 | 2,187 | 13,122 |
| Xeon Platinum 8488C | Amazon Linux 2023, 6.12.120-145.220 x86-64 | 2,187 | 13,122 |

## Independent check

Each of six requests was withheld, reserved without a full response,
or completed. Each of the 729 combinations ran with zero, one or both
notices delivered in order. The test enumerated all 64 possible sets of
handler calls compatible with each observation and combined the possible
calls. An unanswered order is safe to repeat only if it appears in none of
those sets. The test also checked the exact server limit, rejected late
handoffs and verified that the pool retired on the first notice.

The example reported Complete, Unknown, Unknown when the second notice
was lost. With both notices, only stream 7 changed to Unprocessed.

## Frame check

On each Linux host, GCC 11.5.0 compiled the in-memory C probe with
`-std=c11 -Wall -Wextra -Werror` at both `-O0` and `-O2`. Each binary
ran once against libnghttp2 1.59.0. All four runs produced these events.

```text
first=2147483647 new=no complete=3 open=5,7
last=5 refused=7 open=5
after GOAWAY complete=5
```

The library parsed requests through 7. The probe withheld 7 from
application processing and sent the final limit 5. The client reported
REFUSED_STREAM for 7 in its local close callback. The server sent no
reset frame. The client still received a complete response for 5.
That is the success path for the order that remained unknown in the
disconnect example.

The probe uses empty POST bodies, in-memory frame transfers and a PING
round trip. It exercises protocol behavior. It measures neither network
timing nor application persistence. The Rust model assumes serialized
admission. A real server must enforce that ordering.
