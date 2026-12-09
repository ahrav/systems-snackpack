"""Single-partition stock and restart position. Record 40 adds five units."""
import sqlite3
import sys


def initialize(db):
    with db:
        db.execute("CREATE TABLE inventory (grant_id INTEGER, pos INTEGER, stock INTEGER)")
        db.execute("INSERT INTO inventory VALUES (7, 40, 10)")
        db.execute("CREATE TABLE unguarded (stock INTEGER)")
        db.execute("INSERT INTO unguarded VALUES (10)")


def install(db, grant):
    """Called by the trusted assignment authority with an already ordered grant."""
    with db:
        return db.execute(
            "UPDATE inventory SET grant_id = ? WHERE grant_id < ?", (grant, grant)
        ).rowcount


def apply(db, grant, offset, delta):
    """One atomic write for the dense log. Zero rows covers stale, gap, or replay."""
    with db:
        return db.execute(
            """UPDATE inventory SET stock = stock + ?, pos = pos + 1
               WHERE grant_id = ? AND pos = ?""",
            (delta, grant, offset),
        ).rowcount


def attempt(db, grant, offset, delta):
    # Drive both policies with the same callback.
    with db:
        db.execute("UPDATE unguarded SET stock = stock + ?", (delta,))
    return apply(db, grant, offset, delta)


def state(db):
    return db.execute(
        "SELECT grant_id, pos, inventory.stock, unguarded.stock FROM inventory, unguarded"
    ).fetchone()


if __name__ == "__main__":
    path, action, *args = sys.argv[1:]
    with sqlite3.connect(path) as connection:
        if action == "init":
            initialize(connection)
        elif action == "install":
            print(install(connection, *map(int, args)))
        elif action == "attempt":
            print(attempt(connection, *map(int, args)))
        elif action == "state":
            print(*state(connection))
        else:
            raise SystemExit("expected init, install, attempt or state")
