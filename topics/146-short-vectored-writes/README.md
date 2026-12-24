# Topic 146. Handling short vectored writes

A vectored write offers several buffers in order. One successful call can
accept a prefix ending inside any buffer. Keep the remaining slices alive.
Their bytes, appended to the accepted prefix, must reproduce the frame.

Run from the workspace root.

```sh
cargo run -p short-vectored-writes --example short
cargo test -p short-vectored-writes -- --nocapture
```

The sender offers `4:`, `RUST` and `,`. Five bytes fit. The first two consume
the length field. Three more consume `RUS`. Resume with `T` and `,`.
Restarting the payload repeats three bytes. Skipping the payload loses one.
The example prints `accepted=5 left=2`, then `accepted=2 left=0`.

## Use one cursor per pending frame

`step` attempts one write. Keep one writer in charge until the frame finishes.
Each retry uses the same mutable view of the remaining descriptors.

| Outcome | Action |
| --- | --- |
| Positive count | Drop whole slices and trim the first partial slice by the remaining count. |
| Interrupted | Retry from the same byte. |
| WouldBlock | Keep the suffix and wait for writable readiness. |
| Empty queue | Finish. Skip empty slices before calling the writer. |
| Zero with pending bytes | Report WriteZero and stop. |
| Broken stream | Stop. Use the application protocol to resolve delivery before replay. |

With edge-triggered readiness, drain until blocked or complete. Schedule a
local continuation if a fairness limit ends the turn early. A second writer
could otherwise insert bytes between a short write and its continuation.

Coalescing into one buffer simplifies the offset and costs a copy. Sending
one slice per call can take more calls. Vectored writes keep existing buffers
in place and need descriptor accounting. The example caps calls at 16 slices.
Check the destination's byte and vector limits. Local acceptance leaves peer
processing unknown. These rules cover byte streams. Datagram boundaries carry
separate semantics.

See [observations](results.md) for the flat-byte oracle and socket check.

## Sources

- [Linux writev](https://man7.org/linux/man-pages/man2/writev.2.html) defines order, counts and limits.
- [Rust Write](https://doc.rust-lang.org/std/io/trait.Write.html#method.write_vectored) defines the concatenated input and fallback.
- [Rust IoSlice](https://doc.rust-lang.org/std/io/struct.IoSlice.html#method.advance_slices) describes advancing across buffers.
- [Linux write](https://man7.org/linux/man-pages/man2/write.2.html) specifies short success and interruption.
- [Linux epoll](https://man7.org/linux/man-pages/man7/epoll.7.html) covers edge-triggered readiness and starvation.
- [Linux send](https://man7.org/linux/man-pages/man2/send.2.html) distinguishes local acceptance from delivery.
