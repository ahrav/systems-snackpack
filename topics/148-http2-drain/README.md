# 148. Drain an HTTP/2 connection

Stop opening streams on receipt of the first GOAWAY. Keep processing
responses on the old connection. Use the last limit the client received
to classify unanswered requests when that connection closes.

| POST /orders stream | Client saw only the first notice | Client also saw limit 5 |
| --- | --- | --- |
| 3, received 201 | complete | complete |
| 5, reached the handler | unknown | unknown |
| 7, held below the handler | unknown | unprocessed |

The server first sends NO_ERROR with the largest stream ID. Allow at
least one round trip for requests in transit. Serialize the final
admission decision with every application handoff. Include every reserved
stream in the upper bound, even if its handler finished. Announcing the
last completed ID, 3, would allow a second order on 5.

The protocol layer still processes header compression updates and accounts
for DATA bytes against the connection window on discarded streams. Keep
admitted requests running until completion or a deadline. A client can
repeat an unprocessed POST on a fresh connection if it retained the body
and has budget. Resolve an unknown outcome by looking up the order or by
using an application contract that makes repetition safe.

## Run

From the workspace root, run the Rust model and its tests.

```sh
cargo run -p http2-drain --example orders
cargo test -p http2-drain -- --show-output
```

The last entry changes from Unknown to Unprocessed. The model assumes
distinct decoded requests and one owner of the admission decision. It
checks GOAWAY and complete responses. A separate REFUSED_STREAM reset can
also prove that a particular request never reached the application.

Run the small client decision with Python 3. For a frame-level check,
use a C11 compiler and libnghttp2 development headers on Linux.

```sh
cd topics/148-http2-drain
python3 examples/orders.py
cc -std=c11 -Wall -Wextra -Werror -O2 examples/frames.c -lnghttp2 -o /tmp/drain-frames
/tmp/drain-frames
```

The C probe takes the successful completion branch for 5. Its client
receives a response after the second notice. See [results](results.md).

## Sources

- [RFC 9113 §6.8](https://www.rfc-editor.org/rfc/rfc9113.html#section-6.8) defines shutdown, repeated limits and remaining protocol duties.
- [RFC 9113 §8.7](https://www.rfc-editor.org/rfc/rfc9113.html#section-8.7) defines unprocessed requests and the application handoff.
- [RFC 9110 §9.2.2](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2) covers idempotence and retry policy.
- nghttp2 documents the [initial notice](https://nghttp2.org/documentation/nghttp2_submit_shutdown_notice.html) and [final limit](https://nghttp2.org/documentation/nghttp2_submit_goaway.html).
