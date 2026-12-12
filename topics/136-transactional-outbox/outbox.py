"""Replay an accepted publication after losing the broker reply."""
import sqlite3


def setup(orders, rewards):
    orders.executescript("""
        CREATE TABLE orders(id INTEGER PRIMARY KEY);
        CREATE TABLE outbox(id TEXT PRIMARY KEY, points INT, sent INT);
    """)
    rewards.executescript("""
        CREATE TABLE inbox(id TEXT PRIMARY KEY, points INT);
        CREATE TABLE balance(total INT);
        INSERT INTO balance VALUES (0);
    """)


def place(db):
    with db:
        db.execute("INSERT INTO orders VALUES (42)")
        db.execute("INSERT INTO outbox VALUES ('E42', 7, 0)")


def pending(db):
    return db.execute("SELECT id, points FROM outbox WHERE sent=0").fetchone()


def mark_sent(db, event):
    with db:
        db.execute("UPDATE outbox SET sent=1 WHERE id=?", (event,))


def credit(db, event, points):
    with db:
        new = db.execute(
            "INSERT INTO inbox VALUES (?, ?) ON CONFLICT(id) DO NOTHING",
            (event, points),
        ).rowcount
        if new:
            db.execute("UPDATE balance SET total = total + ?", (points,))
        elif db.execute("SELECT points FROM inbox WHERE id=?", (event,)).fetchone() != (points,):
            raise ValueError("event ID reused with different points")


def main():
    orders = sqlite3.connect(":memory:")
    rewards = sqlite3.connect(":memory:")
    setup(orders, rewards)
    place(orders)
    broker = []
    for confirmed in (False, True):
        row = pending(orders)
        broker.append(row)
        if confirmed:
            mark_sent(orders, row[0])
    for row in broker:
        credit(rewards, *row)
    print(len(broker), sum(p for _, p in broker),
          rewards.execute("SELECT total FROM balance").fetchone()[0])


if __name__ == "__main__":
    main()
