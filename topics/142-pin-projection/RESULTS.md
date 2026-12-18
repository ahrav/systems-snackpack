# Verification on 2026-12-18

The three hosts ran the same archive from commit
`e5f69e4a10ad63b7feeaf39fbcf24f1bfea18157`.
The SHA-256 of `git archive e5f69e4 Cargo.toml rust-toolchain.toml topics/142-pin-projection`
was `70d6f9f53cdc009db32f0865d426204b35597d17101164abf33a36a7958de080`.

| Platform | CPU | Tests per build | Doctests | Example |
| --- | --- | --- | --- | --- |
| Darwin 25.6.0 arm64 | Apple M5 Pro | 3 passed | 3 passed | matched |
| Linux 6.12.120 aarch64 | Arm part 0xd40 | 3 passed | 3 passed | matched |
| Linux 6.12.120 x86-64 | Intel Xeon Platinum 8488C | 3 passed | 3 passed | matched |

Each host used Rust 1.93.1 with default test and release profiles, one run
each. The example used `rustc --edition=2024`. Each host also compiled the
negative doctest directly. The compiler rejected `get_mut().take()` with
E0277 because the async child lacks `Unpin`. The movable handle doctest passed.

## Oracle

Two slots start with fresh children. Each step polls the first slot, swaps
the two owning handles, clears the first slot or installs a fresh child
there. [The test](src/tests.rs) enumerates all 65,536 eight-step histories.
An independent model uses IDs and three states (fresh, waiting and empty).
It predicts each poll result, slot occupancy and the sequence of bytes
read by destructors. The test also checks each live child's address across
steps. A reused address may belong to a new ID.

Cancellation before the first poll constructs zero guards. A pending child
drops one guard on cancellation, replacement or unwind. On completion the
guard drops once, and clearing the completed child adds no second entry.

## Interpreter check

On macOS, Miri 7df81381d0 flagged an earlier closure that borrowed the
one-shot flag mutably. Under Stacked Borrows, inspecting the suspended
future via a shared reference invalidated that borrow. The closure now
owns the flag with `move`. The guard still borrows the byte. Both Stacked
Borrows and Tree Borrows passed the revised three tests with 64 three-step
histories each. Both alias models are experimental.

```sh
cargo +nightly miri test -p pin-projection --lib
MIRIFLAGS=-Zmiri-tree-borrows cargo +nightly miri test -p pin-projection --lib
```

These checks cover a single-threaded driver and a fixed suspension point.
They establish neither an async state layout nor a general soundness proof.
They measure no runtime performance.
