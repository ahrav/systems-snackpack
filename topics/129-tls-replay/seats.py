"""One reservation row also stores the result. Run with python3 seats.py."""

import sqlite3
from contextlib import closing
from pathlib import Path
from tempfile import TemporaryDirectory


def reserve(path, caller, key, show):
    # The caller identity is assumed authenticated and authorized on every attempt.
    with closing(sqlite3.connect(path)) as db, db:
        db.execute(
            "INSERT INTO reservations(caller, intent, show) VALUES (?, ?, ?) "
            "ON CONFLICT(caller, intent) DO NOTHING",
            (caller, key, show),
        )
        seat, original = db.execute(
            "SELECT seat, show FROM reservations WHERE caller = ? AND intent = ?",
            (caller, key),
        ).fetchone()
        if original != show:
            raise ValueError("operation ID reused for a different show")
        return seat


def main():
    with TemporaryDirectory() as directory:
        path = Path(directory) / "seats.db"
        with closing(sqlite3.connect(path)) as db:
            db.execute(
                "CREATE TABLE reservations (seat INTEGER PRIMARY KEY, "
                "caller TEXT NOT NULL, intent TEXT NOT NULL CHECK(length(intent)>0), "
                "show TEXT NOT NULL, UNIQUE(caller, intent))"
            )
        first = reserve(path, "alice", "K", "matinee")
        retry = reserve(path, "alice", "K", "matinee")
        assert first == retry == 1
        try:
            reserve(path, "alice", "K", "evening")
        except ValueError:
            pass
        else:
            raise AssertionError("conflicting reuse succeeded")
        assert reserve(path, "alice", "K2", "matinee") == 2
        assert reserve(path, "bob", "K", "matinee") == 3
        with closing(sqlite3.connect(path)) as db:
            assert db.execute("SELECT count(*) FROM reservations").fetchone() == (3,)
        print("SQLite", sqlite3.sqlite_version, "retry=1 conflict=rejected new_key=2 other_caller=3")


if __name__ == "__main__":
    main()
