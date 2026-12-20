# Topic 1: SWAR vs SIMD vs scalar code

This crate counts bytes equal to a target with five entry points.

- `count_eq_scalar` scans every byte.
- `count_eq_swar_prefilter` skips scalar checks for eight-byte words that contain no match.
- `count_eq_neon` uses AArch64 NEON when the current CPU supports it and falls back to scalar code elsewhere.
- `count_eq_swar` counts an exact mask for each full word.
- `count_eq_simd` selects SSE2 on x86-64, NEON on AArch64 or the byte loop.

[Round 2](rounds/02.md) compares match distributions and vectorization.
The example prints the byte loop, prefilter, exact SWAR and SIMD counts in order.

```bash
cargo run -p systems-snackpack-topic-001 --example count_eq
```

Run the original three-way benchmark.

```bash
cargo bench -p systems-snackpack-topic-001 --bench throughput
```
