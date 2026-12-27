# Compatibility checks, 2026-12-27

Input was 4,097 bytes. The new client requests 1,024-byte blocks. Both
libraries advertise the same SONAME. Each cell starts a fresh process.

| Client | Original library | Dual library |
| --- | --- | --- |
| Shipped, needs BLK_1 | 2 | 2 |
| New, needs BLK_2 | Missing version | 5 |

Both Linux machines gave these results under the default binding policy
and with `LD_BIND_NOW=1`. Loader traces showed the old client binding to
BLK_1 even when BLK_2 was the default. Two controls distinguished failure modes.

- A library defined both version nodes but exported only `spare` at BLK_2.
  The new client reported an undefined `blocks` symbol at BLK_2.
- A faulty implementation kept the BLK_1 signature and counted 1,024-byte
  blocks. The old client returned 5. The oracle found the first mismatch
  at 1,025 bytes, where it expected 1 and received 2.

The original object referenced bare `blocks`. Linking that object against
the dual library produced a `JUMP_SLOT` relocation for `blocks@BLK_2`.
We inspected the result without executing the mismatched call.

Each Linux host passed 57,365 oracle comparisons. For each size the oracle
tested 0 through 8,193 bytes and INT_MAX. It widened the sum before rounding
up. The implementation divided first and checked the remainder. The fixed
call ran against both libraries. The sized call used 1, 3, 1,024, 4,096 and
INT_MAX on the dual library.

- Linux AArch64 (CPU part 0xd40) and x86-64 (Xeon Platinum 8488C) ran Amazon
  Linux 2023.12.20261219, kernel 6.12.120-145.220, glibc 2.34, GCC 11.5.0
  and GNU binutils 2.41. Each library used `-O2 -fPIC -shared`, the SONAME
  and a version script. Demo clients used GCC defaults. Oracle clients used
  `-O2 -Wall -Wextra -Werror`.
- Both Linux hosts and macOS 26.7.4 on Apple M5 Pro passed the Rust tests
  and example with rustc 1.93.1 at optimization levels 0 and 3. macOS ran
  the portable model only.

These are correctness checks. They cover this versioned ELF setup and make
no timing claim.
