# Primary sources

- [DWARF 5, section 6.4](https://dwarfstd.org/doc/DWARF5.pdf#page=189) defines the virtual unwind table and canonical frame address.
- [Arm procedure call standard](https://github.com/ARM-software/abi-aa/blob/main/aapcs64/aapcs64.rst#the-frame-pointer) describes the two-word record and its limits.
- [Linux x86 call-chain collection](https://github.com/torvalds/linux/blob/master/arch/x86/events/core.c) follows saved frame links in perf_callchain_user.
- [GCC optimization flags](https://gcc.gnu.org/onlinedocs/gcc/Optimize-Options.html) cover leaf frame omission and sibling calls. [GCC code generation](https://gcc.gnu.org/onlinedocs/gcc/Code-Gen-Options.html) describes asynchronous unwind tables.
- [GCC return addresses](https://gcc.gnu.org/onlinedocs/gcc/Return-Address.html) explains frame addresses and return address representation.
- [glibc backtrace](https://github.com/bminor/glibc/blob/master/debug/backtrace.c) calls the runtime unwinder.
- [perf record](https://man7.org/linux/man-pages/man1/perf-record.1.html) documents recording modes. [perf script](https://man7.org/linux/man-pages/man1/perf-script.1.html) controls inline expansion.
- [GNU addr2line](https://sourceware.org/binutils/docs/binutils/addr2line.html) describes inline lookup. [GNU readelf](https://sourceware.org/binutils/docs/binutils/readelf.html) describes frame dumps.
- [GDB tail calls](https://sourceware.org/gdb/current/onlinedocs/gdb.html/Tail-Call-Frames.html) explains when a debugger can infer a missing caller.
