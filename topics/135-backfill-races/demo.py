"""Compare the saved-price update with and without its revision condition."""
import sqlite3

for guarded in (False, True):
    db = sqlite3.connect(":memory:", isolation_level=None)
    db.execute("CREATE TABLE price(id INTEGER PRIMARY KEY, unit, rev, pair)")
    db.execute("INSERT INTO price VALUES (42, 1000, 7, NULL)")
    unit, rev = db.execute("SELECT unit, rev FROM price WHERE id=42").fetchone()
    db.execute("UPDATE price SET unit=1200, rev=8, pair=2400 WHERE id=42")
    sql = "UPDATE price SET pair=? WHERE id=42"
    args = (2 * unit,)
    if guarded:
        sql += " AND rev=?"
        args += (rev,)
    changed = db.execute(sql, args).rowcount
    pair, expected = db.execute("SELECT pair, 2*unit FROM price").fetchone()
    print(guarded, changed, pair, expected)
    assert (changed, pair, expected) == ((0, 2400, 2400) if guarded else (1, 2000, 2400))
    db.close()
