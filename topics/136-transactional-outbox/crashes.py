"""Exit during real SQLite transactions, then reopen both databases."""
import os
import sqlite3
import subprocess
import sys
import tempfile
from contextlib import closing
from pathlib import Path

from outbox import credit, mark_sent, pending, place, setup

# SQL triggers interrupt the actual writer before its transaction commits.
CUTS = {
    "order": "INSERT ON orders",
    "event": "INSERT ON outbox",
    "sent": "UPDATE ON outbox",
    "receipt": "INSERT ON inbox",
    "balance": "UPDATE ON balance",
}


def crash(cut):
    db = sqlite3.connect("orders" if cut in ("order", "event", "placed", "sent", "marked")
                         else "rewards")
    if cut in CUTS:
        db.create_function("stop", 0, lambda: os._exit(71))
        db.execute(f"CREATE TEMP TRIGGER fail AFTER {CUTS[cut]} BEGIN SELECT stop(); END")
    if cut in ("order", "event", "placed"):
        place(db)
    elif cut in ("sent", "marked"):
        mark_sent(db, "E42")
    else:
        credit(db, "E42", 7)
    os._exit(72)


def check(cut, root):
    with closing(sqlite3.connect(root / "orders")) as a, closing(sqlite3.connect(root / "rewards")) as b:
        setup(a, b)
        if cut not in ("order", "event", "placed"):
            place(a)
    result = subprocess.run([sys.executable, Path(__file__).resolve(), cut], cwd=root, timeout=10)
    assert result.returncode == (71 if cut in CUTS else 72), result
    with closing(sqlite3.connect(root / "orders")) as a, closing(sqlite3.connect(root / "rewards")) as b:
        committed = cut not in ("order", "event")
        assert list(a.execute("SELECT * FROM orders")) == ([(42,)] if committed else [])
        assert list(a.execute("SELECT * FROM outbox")) == (
            [("E42", 7, int(cut == "marked"))] if committed else [])
        assert pending(a) == (("E42", 7) if committed and cut != "marked" else None)
        assert list(b.execute("SELECT * FROM inbox")) == ([("E42", 7)] if cut == "credited" else [])
        assert list(b.execute("SELECT total FROM balance")) == [(7 if cut == "credited" else 0,)]
        if committed:
            for _ in range(2):
                credit(b, "E42", 7)
            try:
                credit(b, "E42", 8)
            except ValueError:
                pass
            else:
                raise AssertionError("accepted a changed payload")
            credit(b, "E43", 7)
            assert list(b.execute("SELECT total FROM balance")) == [(14,)]
        print(cut, "ok")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions")
    if len(sys.argv) > 1:
        crash(sys.argv[1])
    for point in (*CUTS, "placed", "marked", "credited"):
        with tempfile.TemporaryDirectory() as tmp:
            check(point, Path(tmp))
