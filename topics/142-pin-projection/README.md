# 142. Rust pin projection and address stability

Keep a suspended child at its address until its destructor runs there.
The child in [the example](examples/pin.rs) borrows a byte across an await.
Its guard reads the byte even when cancellation skips the rest of the body.

![A pinned handle changes owners while the suspended child keeps its address.](pin.svg)

## Choose which value moves

| Storage | Allowed operation | Cost or constraint |
| --- | --- | --- |
| `Pin<&mut Option<F>>` | Project with `as_pin_mut()`. Cancel with `set(None)`. | The child lives inline. Its parent must keep it pinned. |
| `Option<Pin<Box<F>>>` | Take the owning handle and put it in another slot. | A separate allocation for a nonzero-sized child and an indirection. |
| `Option<F>` with `F: Unpin` | Take or replace the child after polling. | Excludes address-sensitive async futures. |

[The library](src/lib.rs) takes a pinned borrow. Use `std::pin::pin!` for a
local slot or `Box::pin` for transferable ownership. A pending child stays in
its slot. A ready child yields its output and the library clears the slot.
A later call sees an empty slot and skips the poll.

A custom parent can project a child as `Pin<&mut F>` and a poll counter as
`&mut usize`. An inline child with structural pinning restricts the parent's
`Unpin` implementation. Check the destructor and every safe method for ways
to move that child. Use generated projection for custom layouts. Keep a
pinned value's storage valid until destruction, even after a borrow ends.
Leaking the owner can leave the allocation and its contents live indefinitely.

## Reproduce from the repository root

```sh
cargo run -p pin-projection --example pin
cargo test -p pin-projection --lib -- --show-output
cargo test -p pin-projection --doc
cargo test -p pin-projection --release --lib
```

The driver manually resumes one read and cancels another. Its no-op waker
is sufficient for this fixed schedule. An executor schedules work on wake.

```text
drop reads 42
Ready(42)
cancel
drop reads 42
```

On completion, Rust evaluates the return value and drops the guard before
the caller can print the result. On cancellation, setting the slot to
`None` runs the suspended guard's destructor in place.

See [results and limits](RESULTS.md) and [primary sources](SOURCES.md).
