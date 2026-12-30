"""Linux socketpair probe. Each empty pipe independently reports its last close."""
import array
import os
import socket as s
from contextlib import ExitStack

INT = array.array("i").itemsize
FULL = s.CMSG_SPACE(4 * INT)


def receive(rx, n, space, stack):
    data, items, flags, _ = rx.recvmsg(n, space, s.MSG_CMSG_CLOEXEC)
    owned = []
    for level, kind, raw in items:
        if (level, kind) == (s.SOL_SOCKET, s.SCM_RIGHTS):
            for fd in array.array("i", raw):
                stack.callback(os.close, fd)
                owned.append(fd)
    assert all(not os.get_inheritable(fd) for fd in owned)
    return data, len(owned), bool(flags & s.MSG_TRUNC), bool(flags & s.MSG_CTRUNC)


def live(reader):
    # With zero bytes written, a reader sees EAGAIN or end of file.
    try:
        assert os.read(reader, 1) == b""
        return False
    except BlockingIOError:
        return True


def probe(label, mode, tag, count, n, space, expected, cancel=False):
    tx, rx = s.socketpair(s.AF_UNIX, mode)
    with tx, rx, ExitStack() as readers:
        rx.settimeout(2)
        inputs = []
        with ExitStack() as originals:
            rights = array.array("i")
            for _ in range(count):
                r, w = os.pipe2(os.O_NONBLOCK | os.O_CLOEXEC)
                readers.callback(os.close, r)
                originals.callback(os.close, w)
                inputs.append(r)
                rights.append(w)
            sent = tx.sendmsg([tag], [(s.SOL_SOCKET, s.SCM_RIGHTS, rights)])
            assert sent == len(tag)
        tx.shutdown(s.SHUT_WR)
        assert all(map(live, inputs))
        with ExitStack() as received:
            first = receive(rx, n, space, received)
            data, got, trunc, cut = first
            before = [live(r) for r in inputs]
            assert before == [i < got for i in range(count)], (label, before, first)
            valid = not (trunc or cut) and got == 3
            if valid and mode == s.SOCK_STREAM and not cancel:
                while len(data) < 3:
                    part, extra, short, lost = receive(rx, 3-len(data), FULL, received)
                    if not part or extra or short or lost:
                        valid = False
                        break
                    data += part
            accepted = valid and not cancel and data == b"JOB"
            assert (*first, accepted) == expected, (label, first, accepted)
        assert not any(map(live, inputs)), label
        print(label, first, "accept", accepted, "writers", sum(before), "-> 0")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled")
    P, S = s.SOCK_SEQPACKET, s.SOCK_STREAM
    ONE = s.CMSG_LEN(INT)
    print("CMSG_LEN(int)", ONE, "CMSG_SPACE(int)", s.CMSG_SPACE(INT))
    probe("control", P, b"JOB", 3, 3, ONE, (b"JOB", 1, False, True, False))
    probe("zero", P, b"JOB", 3, 3, 0, (b"JOB", 0, False, True, False))
    probe("payload", P, b"JOB!", 3, 3, FULL, (b"JOB", 3, True, False, False))
    probe("both", P, b"JOB", 3, 1, ONE, (b"J", 1, True, True, False))
    probe("missing", P, b"JOB", 2, 3, FULL, (b"JOB", 2, False, False, False))
    probe("extra", P, b"JOB", 4, 3, FULL, (b"JOB", 4, False, False, False))
    probe("tag", P, b"BAD", 3, 3, FULL, (b"BAD", 3, False, False, False))
    probe("packet", P, b"JOB", 3, 3, FULL, (b"JOB", 3, False, False, True))
    probe("split", S, b"JOB", 3, 1, FULL, (b"J", 3, False, False, True))
    probe("EOF", S, b"J", 3, 1, FULL, (b"J", 3, False, False, False))
    probe("cancel", S, b"JOB", 3, 1, FULL, (b"J", 3, False, False, False), True)
    probe("stream-cut", S, b"JOB", 3, 1, ONE, (b"J", 1, False, True, False))
