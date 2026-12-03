"""Exercise two hyper-h2 endpoints over an in-memory byte transport."""
import subprocess
import sys

from h2.config import H2Configuration
from h2.connection import H2Connection
from h2.events import DataReceived, StreamEnded
from h2.exceptions import FlowControlError
from h2.settings import SettingCodes


def deliver(src, dst):
    return dst.receive_data(src.data_to_send())


def open_stream(client, server, sid):
    client.send_headers(sid, [(":method", "POST"), (":scheme", "https"),
                              (":authority", "example.test"), (":path", "/")])
    deliver(client, server)
    server.send_headers(sid, [(":status", "200")])
    deliver(server, client)


def pair(upload=65535, reply=65535):
    c, s = [H2Connection(H2Configuration(client_side=x)) for x in (True, False)]
    for peer, window in [(c, reply), (s, upload)]:
        peer.initiate_connection()
        peer.update_settings({SettingCodes.INITIAL_WINDOW_SIZE: window})
    deliver(c, s)
    deliver(s, c)
    deliver(c, s)
    open_stream(c, s, 1)
    return c, s


def exchange(upload, request, reply, response, concurrent):
    peers = pair(upload, reply)
    left = [request, response]
    unread = [0, 0]  # Indexed by sender. Receiver holds these bytes.
    ended = [False, False]
    while not all(ended):
        progress = False
        for i in range(2):
            if ended[i]:
                continue
            j = 1 - i
            src, dst = peers[i], peers[j]
            if unread[i] and (concurrent or ended[j]):
                dst.increment_flow_control_window(unread[i], 1)
                dst.increment_flow_control_window(unread[i])
                deliver(dst, src)
                unread[i] = 0
            n = min(left[i], src.max_outbound_frame_size, src.local_flow_control_window(1))
            if left[i] and n == 0:
                continue
            payload = bytes([i]) * n
            src.send_data(1, payload, end_stream=(left[i] == n))
            events = deliver(src, dst)
            data, = [event for event in events if isinstance(event, DataReceived)]
            assert data.data == payload
            unread[i] += data.flow_controlled_length
            left[i] -= n
            ended[i] = any(isinstance(event, StreamEnded) for event in events)
            assert ended[i] == (left[i] == 0)
            progress = True
        if not progress:
            return True
    return False


def blocked(peer, sid):
    try:
        peer.send_data(sid, b"x")
    except FlowControlError:
        return
    raise AssertionError(f"unexpected credit on stream {sid}")


def trace():
    c, s = pair()
    open_stream(c, s, 3)
    for src, dst in [(c, s), (s, c)]:
        for n in (16384, 16384, 16384, 16383):
            src.send_data(1, b"x" * n)
            deliver(src, dst)
        blocked(src, 1)
        blocked(src, 3)
    for src, dst in [(c, s), (s, c)]:
        dst.increment_flow_control_window(65535, 1)
        deliver(dst, src)
        blocked(src, 1)
        dst.increment_flow_control_window(65535)
        pending = dst.data_to_send()
        blocked(src, 1)  # Update serialized, still unread.
        src.receive_data(pending)
        assert src.local_flow_control_window(3) == 65535
        src.send_data(1, b"x", end_stream=True)
        events = deliver(src, dst)
        assert any(isinstance(event, StreamEnded) for event in events)
        assert src.outbound_flow_control_window == 65534
    # One body byte, one pad-length byte and two padding bytes.
    c.send_data(3, b"x", pad_length=2)
    event, = deliver(c, s)
    assert event.flow_controlled_length == 4
    assert c.outbound_flow_control_window == 65530
    print("both blocked, sibling blocked, stream-only blocked, unread update blocked")
    print("both ended after connection updates, padded byte charged 4")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O to enable checks")
    trace()
    rows = subprocess.check_output([sys.argv[1], "--grid"], text=True).splitlines()
    assert len(set(rows)) == len(rows) == 400
    cycles = 0
    for row in rows:
        *args, expected = map(int, row.split())
        observed = exchange(*args, concurrent=False)
        assert observed == expected, row
        assert not exchange(*args, concurrent=True), row
        cycles += observed
    print(f"{len(rows)} predictions matched, {cycles} cycles, 400 concurrent completions")
