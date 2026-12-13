"""Two FIFO inputs, one sum. Time a scheduled barrier gap and crash SQLite writers."""

import json
import os
import platform
import sqlite3
import statistics
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

LOGS = ((10, 7), (3, 5, 2))
TRUTH = sum(map(sum, LOGS))
CLOCK = time.perf_counter_ns
MODES = ("aligned", "unaligned")


def prepare(file):
    with sqlite3.connect(file) as db:
        db.execute("CREATE TABLE checkpoints(id PRIMARY KEY, total, a, b, channel BLOB)")
        db.execute("INSERT INTO checkpoints VALUES (41,0,0,0,X'')")
    db.close()


def write(file, mode, gap, pad, stop):
    db = sqlite3.connect(file)
    db.execute("PRAGMA synchronous=FULL")
    # The first four bytes of each fixed-size message encode its value.
    pending = [struct.pack("<I", x) + bytes(pad) for x in LOGS[1][:2]]
    early = mode == "unaligned"
    live = LOGS[0][0]
    frozen = live
    start = CLOCK()  # A's barrier, followed immediately by A1.
    if early:
        live += LOGS[0][1]
        applied = CLOCK()
    if stop == "first":
        os._exit(71)
    if gap:
        time.sleep(gap / 1000)
    for message in pending:
        live += struct.unpack_from("<I", message)[0]
    # B's barrier. The local snapshot can now be completed.
    last = CLOCK()
    if early:
        channel = b"".join(pending)
    else:
        channel = b""
        frozen = live
        live += LOGS[0][1]
        applied = CLOCK()
    assert live + LOGS[1][2] == TRUTH
    db.execute("INSERT INTO checkpoints VALUES (42,?,1,2,?)", (frozen, channel))
    if stop == "partial":
        os._exit(72)
    db.commit()
    done = CLOCK()
    if stop == "durable":
        os._exit(73)
    db.close()
    return dict(fast_ms=(applied-start)/1e6, gap_ms=(last-start)/1e6,
                complete_ms=(done-start)/1e6, channel_bytes=len(channel))


def recover(file, pad):
    start = CLOCK()
    db = sqlite3.connect(file)
    epoch, total, a, b, channel = db.execute(
        "SELECT * FROM checkpoints ORDER BY id DESC LIMIT 1").fetchone()
    db.close()
    saved = total
    assert len(channel) % (4 + pad) == 0
    for pos in range(0, len(channel), 4 + pad):
        total += struct.unpack_from("<I", channel, pos)[0]
    total += sum(LOGS[0][a:]) + sum(LOGS[1][b:])
    elapsed = (CLOCK() - start) / 1e6
    assert total == TRUTH
    return dict(epoch=epoch, saved=saved, total=total, restore_ms=elapsed)


def one(mode, gap, pad):
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder) / "points.db"
        prepare(file)
        result = write(file, mode, gap, pad, None)
        result.update(recover(file, pad))
        assert result["epoch"] == 42
        assert result["saved"] == (18 if mode == "aligned" else 10)
        assert result["channel_bytes"] == (0 if mode == "aligned" else 2*(pad+4))
        return dict(mode=mode, gap=gap, pad=pad, **result)


def crashes():
    for mode in MODES:
        for phase, code in (("first", 71), ("partial", 72), ("durable", 73)):
            with tempfile.TemporaryDirectory() as folder:
                file = Path(folder) / "points.db"
                prepare(file)
                child = subprocess.run([sys.executable, __file__, "exit", file, mode, phase],
                                       timeout=15, check=False)
                assert child.returncode == code
                result = recover(file, 0)
                assert result["epoch"] == (42 if phase == "durable" else 41)
                print(mode, phase, "restored", result["epoch"], "points", result["total"])


def measure():
    print(platform.platform(), platform.python_version(), "SQLite", sqlite3.sqlite_version)
    for gap, pad in ((0, 0), (40, 0), (40, 524284)):
        rows = []
        for block in range(10):
            for mode in (MODES if block % 2 == 0 else MODES[::-1]):
                raw = subprocess.check_output(
                    [sys.executable, __file__, "one", mode, str(gap), str(pad)], timeout=15)
                row = dict(block=block, **json.loads(raw))
                rows.append(row)
                print(json.dumps(row))
        for mode in MODES:
            selected = [r for r in rows if r["mode"] == mode]
            print("gap", gap, "pad", pad, mode, "channel", selected[0]["channel_bytes"])
            for metric in ("fast_ms", "gap_ms", "complete_ms", "restore_ms"):
                values = [r[metric] for r in selected]
                print(metric, "median min max", *(f"{x:.6f}" for x in
                      (statistics.median(values), min(values), max(values))))


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled")
    args = sys.argv[1:]
    if not args:
        crashes()
        measure()
    elif args[0] == "exit":
        write(args[1], args[2], 0, 0, args[3])
    elif args[0] == "one":
        print(json.dumps(one(args[1], int(args[2]), int(args[3]))))
    else:
        raise SystemExit("Usage: python3 experiment.py")
