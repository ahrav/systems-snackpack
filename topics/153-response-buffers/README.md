# 153. Bound response buffers for slow clients

Reserve a slot before generating a chunk. Return it when the last owner drops
the allocation. HTTP/2 limits what the peer accepts. The application must
separately bound what it prepares.

A client stops consuming an export on stream A while it reads status on B.
Both streams use one connection. A writer holds the final byte of A1.
The application queues hold A2 and B1. The three views cover 32,769 bytes.
Their arrays still occupy 49,152 bytes. A reset drops queued A2. The writer
keeps A1 charged until it releases the last view.

![Allocation ownership across a reset](buffers.png)

One event loop owns one pool. Four streams use two connections. Each slot
holds 16 KiB. A stream may hold two slots, a connection three, and the pool
five. That caps covered storage at 32, 48 and 80 KiB respectively.
The tests also allow a stream to use all three connection slots.

`Pool::build` checks every limit before it allocates or calls the producer.
A refusal leaves the counters unchanged. An accepted fill owns a charge
even if it unwinds. `Chunk::tail` shares the backing allocation and its
charge. A reset closes admission. The caller stops production and drops
queued handles. Existing handles still own the data.

At saturation, pause the producer or reject the work. Bound the number and
age of waiters. Keep reading control frames and process write completions.
Schedule streams with credit. A connection with zero credit stalls all
nonempty DATA until the peer advances the connection window.

Budget headers, task state, handle counts, copies, TLS and socket buffers
separately. An 80 KiB pool in each of eight workers would allow 640 KiB.
Use one shared accounting boundary or partition the process budget.

## Reproduce

From this directory, use Rust 1.93+ and Python 3. The Linux frame check
needs a C compiler and the libnghttp2 development package.

```sh
python3 examples/trace.py
cargo test --offline
cargo run --offline --example oracle
cargo run --offline --example pressure
sh examples/verify.sh
```

Expect 48, 32, 48 and 32 KiB in the trace and 524,288 passing histories.
The shell script repeats the Rust checks at optimization levels 0 and 3.
On Linux it also connects two nghttp2 sessions in memory. See
[results and limits](results.md) for the workload tradeoff.

## Sources

- [RFC 9113 §§5.2 and 6.9](https://www.rfc-editor.org/rfc/rfc9113.html#section-5.2) defines flow control and the need to read frames promptly.
- [h2 SendStream](https://docs.rs/h2/latest/h2/struct.SendStream.html#method.send_data) documents buffering when callers skip capacity reservation.
- [Bytes sharing](https://docs.rs/bytes/latest/bytes/struct.Bytes.html#sharing) explains how several slices can retain one allocation.
- [nghttp2 stream credit](https://nghttp2.org/documentation/nghttp2_session_get_stream_remote_window_size.html) and [window updates](https://nghttp2.org/documentation/nghttp2_submit_window_update.html) define the two controls in the C probe.
