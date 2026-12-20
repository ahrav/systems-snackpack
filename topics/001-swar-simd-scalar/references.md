# References

- [Rust `core::arch`](https://doc.rust-lang.org/core/arch/index.html)
- [Arm C Language Extensions](https://arm-software.github.io/acle/main/acle.html)
- [Arm Neon intrinsics reference](https://developer.arm.com/architectures/instruction-sets/intrinsics/)

## Round 2

- [glibc byte predicates](https://codebrowser.dev/glibc/glibc/sysdeps/generic/string-fza.h.html#31) distinguish a first match from an exact mask.
- [SSE2 byte equality](https://doc.rust-lang.org/core/arch/x86_64/fn._mm_cmpeq_epi8.html) and [mask extraction](https://doc.rust-lang.org/core/arch/x86_64/fn._mm_movemask_epi8.html) yield one bit per byte.
- [NEON widening sum](https://doc.rust-lang.org/core/arch/aarch64/fn.vaddlvq_u8.html) can hold all 4,080 mask units in one block.
- [LLVM vector reductions](https://llvm.org/docs/Vectorizers.html#reductions) and [rustc vectorizer controls](https://doc.rust-lang.org/rustc/codegen-options/index.html#no-vectorize-loops) explain the byte-loop comparison.
