"""Run the resumable backfill and process-exit tests with Python 3."""
import os
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path


def connect(path):
    return sqlite3.connect(path, isolation_level=None)


def setup(db):
    db.executescript("""
        CREATE TABLE price(id INTEGER PRIMARY KEY, incarnation INTEGER NOT NULL,
            rev INTEGER NOT NULL, unit INTEGER NOT NULL, pair INTEGER);
        INSERT INTO price VALUES(41, 1, 7, 400, NULL),
                                (42, 1, 7, 1000, NULL),
                                (90, 1, 7, 300, NULL);
        CREATE TABLE progress(job INTEGER PRIMARY KEY, last_id INTEGER, upper_id INTEGER);
        INSERT INTO progress VALUES(1, 0, 90);
        CREATE TABLE retry(id INTEGER PRIMARY KEY);
    """)


def next_item(db):
    return db.execute("""
        SELECT g.last_id, p.id, p.incarnation, p.rev, p.unit
        FROM progress g JOIN price p ON p.id > g.last_id AND p.id <= g.upper_id
        WHERE g.job=1 ORDER BY p.id LIMIT 1
    """).fetchone()


def finish(db, saved, crash="never"):
    """A single scanner owns this range. Replayed batches may arrive twice."""
    previous, key, incarnation, revision, unit = saved
    db.execute("BEGIN IMMEDIATE")
    try:
        cursor = db.execute("SELECT last_id FROM progress WHERE job=1").fetchone()[0]
        if cursor != previous:
            db.rollback()
            return "rescan"
        applied = db.execute("""
            UPDATE price SET pair=?
            WHERE id=? AND incarnation=? AND rev=?
        """, (unit * 2, key, incarnation, revision)).rowcount
        if applied:
            disposition = "applied"
        else:
            current = db.execute("SELECT pair, unit FROM price WHERE id=?", (key,)).fetchone()
            if current is None:
                disposition = "deleted"
            elif current[0] == 2 * current[1]:
                disposition = "current"
            else:
                db.execute("INSERT OR IGNORE INTO retry VALUES(?)", (key,))
                disposition = "queued"
        if crash == "after-effect":
            os._exit(41)
        db.execute("UPDATE progress SET last_id=? WHERE job=1", (key,))
        if crash == "before-commit":
            os._exit(42)
        db.commit()
    except BaseException:
        db.rollback()
        raise
    if crash == "after-commit":
        os._exit(43)
    return disposition


def drain(db):
    # Repair one key per transaction using its price at execution time.
    while True:
        with db:
            db.execute("BEGIN IMMEDIATE")
            item = db.execute("SELECT id FROM retry ORDER BY id LIMIT 1").fetchone()
            if item is None:
                return
            db.execute("UPDATE price SET pair=2*unit WHERE id=?", item)
            db.execute("DELETE FROM retry WHERE id=?", item)


def state(db):
    last = db.execute("SELECT last_id FROM progress").fetchone()[0]
    queued = [r[0] for r in db.execute("SELECT id FROM retry ORDER BY id")]
    return last, queued


def exercise(path, crash, foreground):
    db = connect(path)
    setup(db)
    assert finish(db, next_item(db)) == "applied"
    saved = next_item(db)
    assert saved == (41, 42, 1, 7, 1000)
    if foreground == "current":
        db.execute("UPDATE price SET unit=1200, rev=8, pair=2400 WHERE id=42")
    elif foreground == "invalid":
        db.execute("UPDATE price SET unit=1200, rev=8, pair=NULL WHERE id=42")
    elif foreground == "replacement":
        with db:
            db.execute("BEGIN IMMEDIATE")
            db.execute("DELETE FROM price WHERE id=42")
            db.execute("INSERT INTO price VALUES(42,2,7,1200,NULL)")
    elif foreground == "deleted":
        db.execute("DELETE FROM price WHERE id=42")
    db.close()
    proc = subprocess.run([sys.executable, __file__, "--child", str(path), crash,
                           *map(str, saved)], timeout=15)
    assert proc.returncode == {"after-effect": 41, "before-commit": 42, "after-commit": 43}[crash]
    db = connect(path)
    committed = crash == "after-commit"
    expected_queue = [42] if committed and foreground in ("invalid", "replacement") else []
    assert state(db) == (42 if committed else 41, expected_queue)
    stored = db.execute("SELECT pair FROM price WHERE id=42").fetchone()
    expected = {"unchanged": (2000 if committed else None,), "current": (2400,),
                "invalid": (None,), "replacement": (None,), "deleted": None}
    assert stored == expected[foreground]
    disposition = {"unchanged": "applied", "current": "current", "invalid": "queued",
                   "replacement": "queued", "deleted": "deleted"}
    assert finish(db, saved) == ("rescan" if committed else disposition[foreground])
    while (item := next_item(db)) is not None:
        finish(db, item)
    # A newly inserted key below the checkpoint relies on the live writer.
    with db:
        db.execute("BEGIN IMMEDIATE")
        db.execute("INSERT INTO price VALUES(40, 1, 1, 700, NULL)")
        db.execute("INSERT INTO retry VALUES(40)")
    assert next_item(db) is None
    drain(db)
    assert state(db) == (90, [])
    # Independent expected keys and prices, derived from the foreground history.
    expected_rows = [(40, 700, 1400), (41, 400, 800), (90, 300, 600)]
    if foreground != "deleted":
        unit = 1000 if foreground == "unchanged" else 1200
        expected_rows.insert(2, (42, unit, unit + unit))
    actual = db.execute("SELECT id, unit, pair FROM price ORDER BY id").fetchall()
    assert actual == expected_rows, actual
    db.close()


if __name__ == "__main__":
    if sys.argv[1:2] == ["--child"]:
        finish(connect(sys.argv[2]), tuple(map(int, sys.argv[4:])), sys.argv[3])
    else:
        with tempfile.TemporaryDirectory() as tmp:
            for stage in ("after-effect", "before-commit", "after-commit"):
                for change in ("unchanged", "current", "invalid", "replacement", "deleted"):
                    exercise(Path(tmp) / (stage + change), stage, change)
                print(stage, "passed all five foreground histories")
        print("15 process exits, reopened checkpoints and final price tables verified")
