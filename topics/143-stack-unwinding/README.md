# 143. Unwinding optimized production stacks

Check the machine calls before deciding that a profiler lost a caller.
In this example, main calls serve, serve calls route and route calls scan.
The compiler puts mix inside scan. Ignore the capture probe itself.

![Inline scopes, ordinary frames, tail calls and incomplete recovery](stack.svg)

| Observation | Evidence to check |
| --- | --- |
| An address has no name | Match mappings, build IDs and symbols. |
| One address gives two names | Expand inline scopes with addr2line -i. |
| A caller is missing | Look for a jump at the call site. Check whether the caller still needs to resume. |
| Several live callers disappear | Check frame links, the unwind rule for that instruction and the bytes the collector saved. |

## Run

From the repository root, run `cargo test -p stack-unwinding`. On Linux x86-64
or AArch64, run the following with Python 3.9+, GCC 11+, glibc and GNU binutils.

```bash
cd topics/143-stack-unwinding
python3 run.py
```

The driver builds in a temporary directory. It checks the instructions and
traces before timing two ways to collect four callers. The controlled C walker
relies on these builds' frame layout. Keep it inside this fixture.
If a toolchain generates different code, inspect the printed disassembly before
interpreting a failed expectation.

The ordinary and frame-pointer-omitting builds should show
`scan → route → serve → main`. The tail build should show
`scan → serve → main` when route jumps to scan. Debug stripping should leave
the physical calls intact. Each timed process should return 2046745760.

## Read one rule

In the measured x86-64 omit build, scan calls capture at 0x4011c4.
The return address 0x4011c9 resumes scan. Looking up 0x4011c8 locates the
call inside the inline scope. Keep the original PC for an interrupted instruction.
This executable has a fixed load address. Translate relocated addresses using
the matching process mappings.

At that call site, readelf shows `rsp+16` and `c-8`. Add 16 to scan's stack
pointer to find the canonical frame address. Read the eight bytes immediately
below that address to recover the return into route. The Rust function takes
these two offsets as inputs. Any missing byte stops recovery.

A frame-pointer walk follows a linked list. A table-driven walk recovers the
caller from rules indexed by instruction address. Linux perf in DWARF mode
saves registers and a bounded stack copy for later use. A synchronous backtrace
has access to the live stack. These costs and failure modes differ.

See [results](RESULTS.md), [primary sources](SOURCES.md) and the
[skill audit](SKILL-AUDIT.md).
