"""Linux. Deliberately leave control space for just one of three FDs."""
import array
import os
import socket as s

tx, rx = s.socketpair(s.AF_UNIX, s.SOCK_SEQPACKET)
with tx, rx, open(os.devnull, "wb") as f:
    rights = array.array("i", [f.fileno()] * 3)
    tx.sendmsg([b"JOB"], [(s.SOL_SOCKET, s.SCM_RIGHTS, rights)])
    data, items, flags, _ = rx.recvmsg(
        3, s.CMSG_LEN(rights.itemsize), s.MSG_CMSG_CLOEXEC)
    owned = array.array("i")
    try:
        for level, kind, raw in items:
            if (level, kind) == (s.SOL_SOCKET, s.SCM_RIGHTS):
                owned.frombytes(raw)
        cut = bool(flags & s.MSG_CTRUNC)
        ok = (data == b"JOB" and len(owned) == 3
              and not cut and not (flags & s.MSG_TRUNC))
        print(data, len(owned), "CTRUNC", cut, "accept", ok)
    finally:
        for fd in owned:
            os.close(fd)
