# References

- [Rust inline assembly reference](https://doc.rust-lang.org/reference/inline-assembly.html)
- [Rust `target_feature` reference](https://doc.rust-lang.org/reference/attributes/codegen.html#the-target_feature-attribute)
- [LLVM inline assembler expressions](https://llvm.org/docs/LangRef.html#inline-assembler-expressions)
- [Arm CRC32-C intrinsic](https://developer.arm.com/architectures/instruction-sets/intrinsics/__crc32cd)

## Unsigned byte limits

- [Rust NEON minimum](https://doc.rust-lang.org/core/arch/aarch64/fn.vminq_u8.html) and [Rust SSE2 minimum](https://doc.rust-lang.org/core/arch/x86_64/fn._mm_min_epu8.html) specify vector types and required features.
- [LLVM unsigned minimum](https://llvm.org/docs/LangRef.html#llvm-umin-intrinsic) defines the operation on each lane.
- [Rust assembly rules](https://doc.rust-lang.org/reference/inline-assembly.html#r-asm.rules.black-box) limit what the compiler can infer from a template.
