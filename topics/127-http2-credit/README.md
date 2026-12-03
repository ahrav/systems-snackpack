# What this lesson is trying to teach

Topic 127. Two HTTP/2 peers can each be one byte short of finishing a write and wait forever. Identify who can return the missing credit and what that actor is waiting for.

## If you remember only these things

1. Each nonempty DATA frame needs credit on its stream and on the connection in its sending direction.
2. Zero credit explains a pause. A deadlock requires a cycle with no independent action that can restore progress.
3. Run the connection reader even while writes wait. Let the application consume chunks independently of its writes.
4. Grant credit against space freed or reserved. An unbounded queue can exhaust memory.

## One byte left

A client uploads 65,536 bytes on stream 1. The server sends a 65,536-byte response while the upload is in progress. Each application waits for its entire body to go out before consuming the incoming body. The transport parses frames immediately and returns credit only when the application consumes data. There is no extra send queue.

A window is the number of additional DATA payload bytes a sender may transmit. Stream credit applies to one stream. Connection credit is shared by every stream sending in the same direction on that hop. The two directions have independent windows. Both levels start at 65,535 bytes by default. The default frame payload limit is 16,384 bytes.

![Each writer has one byte left at zero credit. A stream update alone leaves shared credit at zero.](credit.png)

Each peer sends three 16,384-byte frames and one 16,383-byte frame. The client's last byte needs a server read. The server defers that read until its own last byte goes out. That byte needs a client read, which the client defers until its own write finishes. The transport has delivered every frame so far. The application schedule prevents the next frame.

Let either peer consume chunks now. A WINDOW_UPDATE for stream 1 restores only stream credit. A separate update for stream ID 0 restores connection credit. Once both arrive, the writer sends its last byte with END_STREAM and can start reading. The figure shows both peers choosing to read. An empty DATA frame with END_STREAM is legal at zero credit, but would omit the last body byte.

A second stream with fresh credit also stalls when shared credit reaches zero. SETTINGS_INITIAL_WINDOW_SIZE adjusts stream windows only. Reducing it can make an active stream window negative. Each proxy hop has its own credit and buffering policy.

## Distinguish two waits

- **No update issued.** Record consumption, queue occupancy and the condition for releasing capacity. If the reader needs the blocked writer to finish, change the application schedule.
- **Update issued but unread.** Record both windows, the last update sent and processed, and writer wakeups. Control frames cost no DATA credit. They still travel in order over TCP. A reader blocked on delivery to a full application queue can leave an update unread. Reserve room for advertised DATA and keep parsing. Recheck eligible streams after a connection update.

Charge the full DATA payload, including the pad-length field and padding. Exclude the nine-byte frame header. Returning only the body length can gradually exhaust credit. hyper-h2 reports the charge as `flow_controlled_length`.

## Choose a progress rule

| Requirement | Policy | Cost or failure condition |
|---|---|---|
| Simultaneous upload and reply | Independently drain chunks within bounded receive capacity | The consumer must release capacity without acquiring resources held by the writer. |
| Response can wait | Drain the request before sending the response | Delays the response. Store or process the request incrementally. |
| Strict body size bound | Reserve capacity for at least one write to finish | Include shared credit used by siblings and any extra buffering. Larger windows alone move the threshold. |

For a streaming transfer, batch updates to reduce control traffic. Ensure the peer can reach the next release threshold with the credit it has. Bound total outstanding credit plus buffered bytes across connections. A deadline can abort a stuck exchange. Successful completion still needs a progress rule.

## Run the model and the frame test

From this directory, use Rust with edition 2024 and Python 3.11 or newer.

```sh
rustc --edition=2024 --test src/main.rs -o tests127
./tests127
rustc --edition=2024 src/main.rs -o model
./model
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python frames.py ./model
```

Expect two passing tests and these lines.

```text
left=[0, 1] deadlock=false
left=[1, 1] deadlock=true
both blocked, sibling blocked, stream-only blocked, unread update blocked
both ended after connection updates, padded byte charged 4
400 predictions matched, 64 cycles, 400 concurrent completions
```

The Rust rule uses positive, fixed windows, unpadded bodies, one active stream and immediate refill upon consumption. If either body fits, that writer can finish, read chunks and let the other writer finish. If neither fits, both eventually wait. A write API that accepts bytes into an extra queue can finish earlier. Check the actual API boundary before applying the rule.

The Python test exchanges serialized frames between two hyper-h2 state machines. It checks received payloads and stream endings. A full turn with neither peer able to send and no pending updates establishes a stall under this schedule. See [results](RESULTS.md).

## Primary sources

- [RFC 9113 §§5.2 and 5.2.2](https://www.rfc-editor.org/rfc/rfc9113.html#section-5.2) explains flow control and prompt frame processing.
- [RFC 9113 §6.1](https://www.rfc-editor.org/rfc/rfc9113.html#section-6.1) and [§6.9](https://www.rfc-editor.org/rfc/rfc9113.html#section-6.9) define DATA accounting, updates and window changes.
- [gRPC flow control](https://grpc.io/docs/guides/flow-control/) describes buffering and the write-before-read risk.
- [hyper-h2 advanced usage](https://python-hyper.org/projects/hyper-h2/en/stable/advanced-usage.html#flow-control) explains padding and returning credit.
