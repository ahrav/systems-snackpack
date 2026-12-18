# Verification on 2026-12-18

Two Linux hosts ran the same archive from commit
`48a803e53d09c4368177a06bf97fab8bfa769e47`.
The SHA-256 of `git archive 48a803e Cargo.toml rust-toolchain.toml topics/142-pin-projection`
was `244e1e17c1c4e4119a234c1be1d696f8829729a785f4503a21d75bca16056dd4`.
Each host checked that hash before extraction. The commit that adds this
revision changes only this file and adds the raw logs
[linux-aarch64.log](results/linux-aarch64.log) and
[linux-x86_64.log](results/linux-x86_64.log).

| Platform | CPU | Tests per build | Doctests | Example |
| --- | --- | --- | --- | --- |
| Linux 6.12.120 aarch64 | Arm part 0xd40 | 6 passed | 3 passed | matched |
| Linux 6.12.120 x86-64 | Intel Xeon Platinum 8488C | 6 passed | 3 passed | matched |

Each host used Rust 1.93.1 and ran each command once.

```sh
cargo run -p pin-projection --example pin
cargo test -p pin-projection --lib -- --show-output
cargo test -p pin-projection --doc
cargo test -p pin-projection --release --lib
```

The two test builds are Cargo's default `test` and `release` profiles. The
doctests ran in the default profile. "Matched" means `cmp` found the
example's output equal to the four lines listed in [README.md](README.md).
Each host also compiled the negative doctest body with
`rustc --edition=2024`. The compiler rejected `get_mut().take()` with
E0277 because the async child lacks `Unpin`.

The macOS arm64 host (Darwin 25.6.0, Apple M5 Pro) ran the first
publication, commit `e5f69e4a10ad63b7feeaf39fbcf24f1bfea18157`, archive
SHA-256 `70d6f9f53cdc009db32f0865d426204b35597d17101164abf33a36a7958de080`.
It passed that commit's three tests per build and three doctests and
printed the same four lines. Commit `48a803e` adds three tests, changes two
doctests and adds an assertion to the example. The macOS host has yet to
run it.

On the aarch64 host, the working tree of commit `48a803e` passed the
workspace checks that CI runs: formatting, Clippy with warnings denied, 656
tests, 193 doctests, benchmark compilation and rustdoc with warnings denied.

## Oracle

Two slots start with fresh children. Each step polls the first slot, swaps
the two owning handles, clears the first slot or installs a fresh child
there. `all_schedules` in [the tests](src/tests.rs) enumerates all 65,536
eight-step histories. An independent model uses IDs and three states (fresh,
waiting and empty). It predicts each poll result, slot occupancy and the
sequence of bytes read by destructors. The test also checks each live
child's address before the first step and after every step. A reused
address may belong to a new ID.

In those histories a pending child drops one guard on cancellation or
replacement. The poll that completes a child adds one entry to the drop
log and leaves the slot empty.

Five single-case tests cover the remaining paths. Cancellation before the
first poll constructs zero guards. A caller's panic after a pending poll
unwinds past the slot and drops one guard. A `pin!` slot completes one
child and then cancels its replacement. A child that holds a `&mut` borrow
across its await resumes after its handle moves. A child whose `poll`
panics stays in its slot until the owner clears it.

## Interpreter check

On macOS, Miri 7df81381d0 flagged an earlier closure that borrowed the
one-shot flag mutably. Inspecting the suspended future through a shared
reference invalidated that borrow. On the aarch64 host, Miri f428d123ab
reports the same error under both Stacked Borrows and Tree Borrows when
`move` is removed from that closure in the tests or in the example. The
closure now owns the flag with `move`. The guard still borrows the byte.
`moved_handle_resumes_a_mutable_self_borrow` keeps a `&mut` borrow across
its await. It passes because the test reaches that child only through
`Pin<&mut Option<F>>`.

Each Linux host ran Miri once under each alias model. The aarch64 host
used nightly rustc 1.98.0 (f428d123a 2026-06-19) with Miri f428d123ab. The
x86-64 host used nightly rustc 1.99.0 (da86f4d07 2026-07-24) with Miri
da86f4d072. Under each model the six tests passed and the example printed
its four lines. Under Miri, `all_schedules` enumerates 256 four-step
histories. Four steps is the shortest history that resumes, cancels or
replaces a suspended child after its handle moved away and back. Both
alias models are experimental.

```sh
cargo +nightly miri test -p pin-projection --lib
cargo +nightly miri run -p pin-projection --example pin
MIRIFLAGS=-Zmiri-tree-borrows cargo +nightly miri test -p pin-projection --lib
MIRIFLAGS=-Zmiri-tree-borrows cargo +nightly miri run -p pin-projection --example pin
```

These checks cover a single-threaded driver and a fixed suspension point.
They establish neither an async state layout nor a general soundness proof.
They measure no runtime performance.
