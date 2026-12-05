# What this lesson is trying to teach

Topic 128 explains why HTTP/3 headers can arrive in full and still wait for
compression state. QPACK sends table updates on an encoder stream. QUIC
preserves byte order within each stream. A request stream can deliver a
reference before the encoder stream delivers its entry.

## If you remember only these things

- The decoder waits if a section requires more inserts than it has processed.
- The encoder counts risk using the inserts the decoder has confirmed.
- A zero risk limit still permits references to confirmed entries.
- Charge the table updates and feedback to the requests that benefit from them.

## Follow one field

A field section is a group of headers or trailers. Our entire section is
`x-region: pacific-northwest`. Stream 0 sends a literal. On the second use,
this encoder inserts the field into the connection's dynamic table and
references it on stream 4. The first entry has absolute index 0.

![One delayed insert and its feedback](trace.png)

The Required Insert Count is one plus the greatest absolute index referenced,
or zero for a section independent of the dynamic table. The count includes
references to dynamic names, even when the value is literal. These are logical
counts. The prefix on the wire uses a wrapped encoding. Base, another prefix
quantity, lets the decoder interpret relative and post-Base indexes.

Here the requirement is 1. Until the decoder processes the complete insert,
stream 4 waits. Stream 8 carries an independent literal and finishes first.
At step 3 the decoder resumes stream 4. At step 4 the encoder releases that
section's outstanding references.

## Track what each peer knows

The encoder's Known Received Count tracks confirmed inserts and duplications.
A section requiring a higher count risks blocking. Count distinct streams with
such outstanding sections against the peer's SETTINGS_QPACK_BLOCKED_STREAMS.
Several sections on one stream consume one allowance. Several streams naming
one unconfirmed entry each consume an allowance.

- Section Acknowledgment releases the earliest outstanding dynamic section
  on that stream and raises the known count to at least its requirement.
- Insert Count Increment advances the known count by a delta. This allows
  reuse after a speculative insert even with a zero blocked-stream limit.
- Stream Cancellation releases outstanding references on the abandoned stream.
  The known count stays unchanged.

QUIC packet acknowledgment confirms transport receipt. QPACK uses its own
feedback to track decoding and table use. Receipt alone leaves references
outstanding. Eviction proceeds oldest first and requires both a confirmed
insert and zero outstanding references. A pinned oldest entry can stop new
insertions. Table space counts the original name and value lengths plus 32
bytes per entry, 57 bytes here.

## Choose a policy

Use the shared static table or literals with independent names for one-off
fields. Allow confirmed dynamic references for repeated fields with strict
latency targets. Consider unconfirmed references when the byte savings justify
the delay risk. Maximum table capacity and blocked-stream limit both default
to zero. Raising capacity alone permits the second policy.

A blocked-stream limit bounds a count. Bound buffered bytes separately.
If blocked request data uses the connection credit needed by the encoder
stream, the missing instruction may never arrive. Reserve stream and connection
credit for complete instructions and keep processing feedback. To diagnose
a wait, record section arrival, required count, insert processing, decode
time and feedback arrival. Compare the counters at each peer.

## Run

Run these commands here with Python 3.11+ and Rust 1.93.1+. Both Python scripts
exit under `python3 -O` or `PYTHONOPTIMIZE`, which strip their assertions.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install pylsqpack==0.3.23
.venv/bin/python demo.py
rustc --edition 2024 --test src/main.rs -o tests
./tests
rustc --edition 2024 src/main.rs -o predict
.venv/bin/python oracle.py ./predict
```

The demo prints the literal, reference, insert and acknowledgment lengths.

```text
4 waits
8 decoded
4 decoded 22 3 20 1
```

The first referenced use costs 24 bytes before table setup. A later reference
and acknowledgment cost four bytes here. See [results](RESULTS.md) for total
bytes and the effect of changing delivery order.

## Sources

- [RFC 9204 §§2.1–2.2](https://www.rfc-editor.org/rfc/rfc9204.html#section-2.1) covers blocking, feedback, eviction and flow control.
- [§3.2](https://www.rfc-editor.org/rfc/rfc9204.html#section-3.2), [§4.4](https://www.rfc-editor.org/rfc/rfc9204.html#section-4.4), [§4.5.1](https://www.rfc-editor.org/rfc/rfc9204.html#section-4.5.1) and [§5](https://www.rfc-editor.org/rfc/rfc9204.html#section-5) define table accounting, feedback, prefixes and settings.
- [pylsqpack](https://pylsqpack.readthedocs.io/en/latest/) exposes the ls-qpack codec.
