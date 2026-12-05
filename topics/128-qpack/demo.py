if not __debug__:
    raise SystemExit("validation uses assert: run without python3 -O or PYTHONOPTIMIZE")

import pylsqpack as q

fields = [(b"x-region", b"pacific-northwest")]
e, d = q.Encoder(), q.Decoder(4096, 1)
d.feed_encoder(e.apply_settings(4096, 1))
_, first = e.encode(0, fields)
assert d.feed_header(0, first)[1] == fields

insert, ref = e.encode(4, fields)
_, literal = e.encode(8, fields)
try:
    d.feed_header(4, ref)
except q.StreamBlocked:
    print("4 waits")
else:
    raise AssertionError("expected a dependency")
assert d.feed_header(8, literal)[1] == fields
print("8 decoded")
assert d.feed_encoder(insert) == [4]
ack, decoded = d.resume_header(4)
assert decoded == fields
e.feed_decoder(ack)
print("4 decoded", len(literal), len(ref), len(insert), len(ack))
