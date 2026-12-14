"""Crash during conversion from an explicit A1 tombstone to a prefix."""
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

from rejoin import a, c, merge, resaved, stale


def compact(path, phase):
    db = sqlite3.connect(path)
    db.execute("PRAGMA synchronous=FULL")
    if phase == "torn":
        # Broken control. Discard the proof before the replacement is durable.
        db.execute("UPDATE article SET tombstone = 0")
        db.commit()
        os._exit(41)
    db.execute("UPDATE article SET prefix = 1")
    db.execute("UPDATE article SET tombstone = 0")
    if phase == "after":
        db.commit()
    os._exit(41)


def exercise(path, phase):
    # B already removed A1. Both encodings have an empty live set.
    db = sqlite3.connect(path)
    db.execute("CREATE TABLE article(tombstone INTEGER, prefix INTEGER)")
    db.execute("INSERT INTO article VALUES (1, 0)")
    db.commit()
    db.close()
    child = subprocess.run([sys.executable, "-B", __file__, str(path), phase], check=False)
    assert child.returncode == 41
    db = sqlite3.connect(path)
    flags = db.execute("SELECT tombstone, prefix FROM article").fetchone()
    db.close()
    assert flags == {"before": (1, 0), "after": (0, 1), "torn": (0, 0)}[phase]
    # For this one-dot migration either durable encoding covers the prefix A1.
    recovered = (set(), {"A": max(flags)})
    return flags, merge(recovered, stale)[0], merge(recovered, resaved)[0]


if __name__ == "__main__":
    if len(sys.argv) == 3:
        compact(sys.argv[1], sys.argv[2])
    with tempfile.TemporaryDirectory() as tmp:
        for stage in ("before", "after", "torn"):
            encoding, old, both = exercise(Path(tmp) / stage, stage)
            expected = {a} if stage == "torn" else set()
            assert old == expected and both == expected | {c}
            print(stage, encoding, "old", sorted(old), "resave", sorted(both))
