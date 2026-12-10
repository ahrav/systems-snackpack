"""Replay one inventory commit twice. Run with python3 replay.py."""
import sqlite3

db = sqlite3.connect(":memory:")
db.executescript("""
    CREATE TABLE stock(sku TEXT PRIMARY KEY, qty INTEGER);
    INSERT INTO stock VALUES ('A', 10), ('B', 7);
    CREATE TABLE progress(pos INTEGER, applied INTEGER);
    INSERT INTO progress VALUES (40, 0);
""")
for end in (80, 80):
    with db:
        pos, = db.execute("SELECT pos FROM progress").fetchone()
        if end <= pos:
            continue
        db.execute("UPDATE stock SET qty = 11 WHERE sku = 'A'")
        db.execute("DELETE FROM stock WHERE sku = 'B'")
        db.execute("INSERT INTO stock VALUES ('C', 4)")
        db.execute("UPDATE progress SET pos = ?, applied = applied + 1", (end,))
print(db.execute("SELECT * FROM stock ORDER BY sku").fetchall())
print(db.execute("SELECT * FROM progress").fetchone())
