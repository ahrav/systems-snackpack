# Stack walk results

The direct frame walk took less time on both machines. Both methods recovered
the same four caller names at the end of every measured process.

| CPU | No walk | Four frame records | glibc backtrace |
| --- | ---: | ---: | ---: |
| Arm 0x41, part 0xd40, r1p1 | 1.59 (1.56 to 1.63) | 3.47 (3.46 to 3.60) | 1,645 (1,625 to 1,679) |
| Xeon Platinum 8488C | 2.07 (1.56 to 4.58) | 4.96 (3.45 to 6.27) | 837 (730 to 1,003) |

Numbers are median nanoseconds per iteration with minimum and maximum in parentheses.
Each process warmed up for 256 calls and timed 100,000 iterations with CLOCK_MONOTONIC.
The driver ran all six orders twice, one new process per mode per block, pinned to CPU 0.
The two walks used the same executable. GCC 11.5 built it with
`-O2 -g -rdynamic -no-pie -fasynchronous-unwind-tables -fno-omit-frame-pointer -fno-optimize-sibling-calls`.
Both hosts ran Amazon Linux kernel 6.12.120-145.219 and glibc 2.34.
The hosts were shared. CPU frequency and sibling activity could vary.

The direct walk checks links against addresses supplied by its own live callers.
It assumes this two-word layout and unsigned return addresses. The library call
requests five addresses and discards the probe. The driver resolves the last
four addresses outside the timer and checks their order. It checks every process
against a geometric sum computed with modular exponentiation. The no-walk loop
keeps the call and arithmetic. The measurements include loop and call costs.

This is a synchronous, fixed-depth comparison. The general library routine does
more work. The gap cannot predict the cost of a sampling agent or the application
cost of retaining frame pointers. Both hosts denied the initial and repeat
user-only perf recordings. Sample coverage, lost events and recording overhead
remain unmeasured.

## Correctness

On both hosts the ordinary and omit builds recovered scan, route, serve and main.
The tail build recovered scan, serve and main. The route instruction changed
from bl to b on Arm and from call to jmp on x86-64. With debug data, one address
resolved to mix and scan. After strip --strip-debug, the omit image kept .eh_frame
and exported names. It recovered the physical callers and lost inline attribution.
GNU readelf warned about gaps in build notes. The logs retain those warnings,
build IDs, instructions and frame rules.

The Rust test compares 105,300 combinations of stack origins, lengths and signed
offsets against an independent byte-by-byte lookup with wider addresses.
It also checks intermediate wraparound. A separate doctest covers the 32-byte
and 48-byte snapshots. Both tests and the doctest passed on macOS arm64 and
both Linux machines. The model covers one little-endian rule.

The measured implementation is commit `9c21e40a26abc65f0e49a948db6d15e04bc38ee6`.
The topic archive for that commit has SHA-256
`7df589876efe4730ff5a3cdab736aff19674b21f849b2dc0ae4a8860ce4b0cc9`.
The logs under results contain the full timing rows.
