"""Replay serialized ls-qpack instructions against the Rust prediction table."""
import itertools
import subprocess
import sys

if not __debug__:
    raise SystemExit("validation uses assert: run without python3 -O or PYTHONOPTIMIZE")

import pylsqpack as q

FIELD = [(b"x-region", b"pacific-northwest")]


def trial(cap, limit, order, burst, warm):
    enc, dec = q.Encoder(), q.Decoder(cap, limit)
    setup = enc.apply_settings(cap, limit)
    dec.feed_encoder(setup)
    update, first = enc.encode(0, FIELD)
    assert not update and dec.feed_header(0, first) == (b"", FIELD)
    sections, feedback = len(first), bytearray()
    headers = {}
    insert = b""
    for i in range(1, burst + 1):
        update, header = enc.encode(4 * i, FIELD)
        assert bool(update) == (cap > 0 and i == 1)
        insert += update
        headers[4 * i] = header
        sections += len(header)

    def accept(result):
        ack, decoded = result
        assert decoded == FIELD
        feedback.extend(ack)

    blocked = set()
    for i in order:
        if i == 0:
            # Hold back the last byte. An incomplete insert cannot unblock anyone.
            assert not dec.feed_encoder(insert[:-1])
            resumed = dec.feed_encoder(insert[-1:])
            assert sorted(resumed) == sorted(blocked)
            for sid in resumed:
                accept(dec.resume_header(sid))
        else:
            try:
                accept(dec.feed_header(4 * i, headers[4 * i]))
            except q.StreamBlocked:
                assert order.index(i) < order.index(0)
                blocked.add(4 * i)

    # This binding returns section ACKs but exposes no standalone increment.
    # With no references, report our single completed insert per RFC 9204 §4.4.3.
    if cap and limit == 0:
        assert not feedback
        feedback.append(1)
    if feedback:
        enc.feed_decoder(bytes(feedback))
    for i in range(burst + 1, burst + 1 + warm):
        extra, header = enc.encode(4 * i, FIELD)
        assert not extra and bool(header[0]) == bool(cap)
        sections += len(header)
        ack, decoded = dec.feed_header(4 * i, header)
        assert decoded == FIELD and bool(ack) == bool(cap)
        if ack:
            enc.feed_decoder(ack)
            feedback.extend(ack)

    costs = (sections, len(setup) + len(insert), len(feedback))
    mask = sum(1 << (sid // 4 - 1) for sid in blocked)
    return mask, costs


rows = subprocess.check_output([sys.argv[1]], text=True).splitlines()
expected = {(k, b): m for k, b, m in (map(int, row.split()) for row in rows)}
assert len(rows) == len(expected) == 80
print("uses cap limit orders sections encoder feedback total min_wait max_wait orders_with_wait")
for burst, warm in [(1, 0), (4, 3)]:
    for cap, limit in [(0, 0)] + [(4096, k) for k in range(burst + 1)]:
        sizes, waits = set(), []
        for order in itertools.permutations(range(burst + 1)):
            before = sum(1 << (i - 1) for i in order[:order.index(0)])
            mask, costs = trial(cap, limit, order, burst, warm)
            assert mask == expected[limit, before], (cap, limit, order, mask)
            sizes.add(costs)
            waits.append(bin(mask).count("1"))
        assert len(sizes) == 1
        costs = sizes.pop()
        print(1 + burst + warm, cap, limit, len(waits), *costs, sum(costs),
              min(waits), max(waits), sum(n > 0 for n in waits))
