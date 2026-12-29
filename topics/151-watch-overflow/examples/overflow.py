"""Exercise a real per-instance loss on Linux, in two private flat directories."""
import ctypes as ct
import os
from pathlib import Path
import struct
from tempfile import TemporaryDirectory

CREATE, DELETE, OVERFLOW = 0x100, 0x200, 0x4000
EVENT = struct.Struct("=iIII")
libc = ct.CDLL(None, use_errno=True)
libc.inotify_init1.argtypes = [ct.c_int]
libc.inotify_add_watch.argtypes = [ct.c_int, ct.c_char_p, ct.c_uint32]


def checked(result):
    if result < 0:
        err = ct.get_errno()
        raise OSError(err, os.strerror(err))
    return result


def drain(fd):
    records = []
    while True:
        try:
            buf = os.read(fd, 65536)
        except BlockingIOError:
            return records
        pos = 0
        while pos < len(buf):
            wd, mask, _, length = EVENT.unpack_from(buf, pos)
            pos += EVENT.size
            name = buf[pos:pos + length].split(b"\0", 1)[0]
            records.append((wd, mask, name))
            pos += length


def watch(roots):
    fd = checked(libc.inotify_init1(os.O_NONBLOCK | os.O_CLOEXEC))
    try:
        return fd, [checked(libc.inotify_add_watch(fd, os.fsencode(p), CREATE | DELETE))
                    for p in roots]
    except BaseException:
        os.close(fd)
        raise


def listing(roots):
    return {p.name + "/" + n for p in roots for n in os.listdir(p)}


def run(base):
    limit = int(Path("/proc/sys/fs/inotify/max_queued_events").read_text())
    if not 1 <= limit <= 131072:
        raise SystemExit(f"queue limit {limit} outside demo range 1..131072")
    build, live = roots = [base / "build", base / "live"]
    for p in roots:
        p.mkdir()
    blue = live / "blue"
    blue.touch()
    fd, (busy, quiet) = watch(roots)
    try:
        cache = listing(roots)
        # Alternate masks to prevent coalescing. Keep at most one temporary file.
        tmp = build / "tmp"
        for _ in range((limit + 1) // 2):
            tmp.touch()
            tmp.unlink()
        blue.unlink()
        records = drain(fd)
        losses = [wd for wd, mask, _ in records if mask & OVERFLOW]
        deletes = sum(wd == quiet and mask & DELETE != 0 for wd, mask, _ in records)
        assert losses == [-1] and deletes == 0
        assert cache == {"live/blue"} and not blue.exists()
        print(f"limit={limit} build_events={sum(wd == busy for wd, _, _ in records)} "
              f"overflow_wd={losses} live_deletes={deletes} stale=live/blue")
        cache = None
    finally:
        os.close(fd)

    fd, (_, quiet) = watch(roots)
    try:
        for attempt in (1, 2):
            candidate = listing(roots)
            if attempt == 1:
                assert candidate == set()
                (live / "green").touch()
            events = drain(fd)
            if events:
                assert events == [(quiet, CREATE, b"green")] and cache is None
                print("scan=1 discard=empty changed=live/green")
                continue
            cache = candidate
            break
        # The controlled writer is now idle. Check with a separate API and a
        # known expected set, so a broken listing cannot agree with itself.
        actual = {str(p.relative_to(base)) for p in base.glob("*/*")}
        assert attempt == 2 and cache == actual == {"live/green"}
        print("scan=2 published=live/green verified=true")
    finally:
        os.close(fd)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled")
    with TemporaryDirectory() as directory:
        run(Path(directory))
