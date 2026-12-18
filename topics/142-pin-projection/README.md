# 142. Rust pin projection and address stability

Keep a suspended child at its address until its destructor runs there.
The child in [the example](examples/pin.rs) borrows a byte across an await.
Its guard reads the byte even when cancellation skips the rest of the body.

![A pinning handle changes owners while the suspended child keeps its address.](pin.svg)

## Choose which value moves

| Storage | Allowed operation | Cost or constraint |
| --- | --- | --- |
| `Option<F>` in a pinned parent, borrowed as `Pin<&mut Option<F>>` | Project with `as_pin_mut()`. Cancel with `set(None)`. | The child lives inline. Its parent must keep it pinned. |
| `Pin<Box<Option<F>>>` | Project the same way through `as_mut()`. Move the owning handle. | One allocation, reused by `set`, and an indirection. |
| `Option<Pin<Box<F>>>` | Take the owning handle and put it in another slot. | A separate allocation for a nonzero-sized child and an indirection. |
| `Option<F>` with `F: Unpin` | Take or replace the child after polling. | Excludes `async` blocks and `async fn` futures, which never implement `Unpin`. |

[The library](src/lib.rs) takes a pinned borrow. `std::pin::pin!(Some(child))`
makes a local slot. `Box::pin(Some(child))` makes a `Pin<Box<Option<F>>>`
whose handle can change owners. A pending child stays in
its slot. A ready child yields its output and the library clears the slot.
A later call sees an empty slot and skips the poll.

A custom parent can project a child as `Pin<&mut F>` and a poll counter as
`&mut usize`. An inline child with structural pinning restricts the parent's
`Unpin` implementation. Check the destructor and every safe method for ways
to move that child. Use generated projection for custom layouts. Keep a
pinned value's storage valid until its destructor returns, even after the
`Pin<&mut T>` borrow ends. A leaked owner skips the destructor. The pinning
contract permits that leak because the allocation and its contents then stay
live indefinitely.

## Reproduce from the repository root

```sh
cargo run -p pin-projection --example pin
cargo test -p pin-projection --lib -- --show-output
cargo test -p pin-projection --doc
cargo test -p pin-projection --release --lib
```

The driver manually resumes one read and cancels another. It calls
`Option::as_pin_mut` and `Pin::set` directly. `poll_slot` packages that
projection and the clear after completion. The driver's no-op waker
is sufficient for this fixed schedule. An executor schedules work on wake.

```text
drop reads 42
Ready(42)
cancel
drop reads 42
```

On completion, the body evaluates the return value and drops the guard before
`poll` returns `Ready(42)`. The driver then clears the slot. On cancellation,
setting the slot to `None` runs the suspended guard's destructor in place.

See [results and limits](RESULTS.md) and [primary sources](SOURCES.md).
