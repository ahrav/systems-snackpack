"""Exercise an exported PostgreSQL snapshot and a restartable SQLite sink.

Run native.sh to start an isolated cluster. The decoder handles the fixed stock
table in this fixture, with one transaction, text columns and protocol v1.
"""
import contextlib
import json
import os
from pathlib import Path
import sqlite3
import struct
import subprocess
import sys


@contextlib.contextmanager
def session(replication=False):
    args = ["psql", "-XqAt", "-v", "ON_ERROR_STOP=1"]
    if replication:
        args.extend(["-d", "dbname=postgres replication=database"])
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, bufsize=1) as proc:
        def query(sql):
            proc.stdin.write(sql + "\n\\echo query_finished\n")
            proc.stdin.flush()
            rows = []
            for line in proc.stdout:
                value = line.rstrip("\n")
                if value == "query_finished":
                    return rows
                rows.append(value)
            raise RuntimeError(f"psql exited during {sql!r}: {proc.wait()}")

        try:
            yield query
        finally:
            proc.stdin.close()


def lsn_number(lsn):
    high, low = lsn.split("/")
    return (int(high, 16) << 32) + int(low, 16)


def messages(query, slot, consume_to=None):
    function = "get" if consume_to else "peek"
    limit = f"'{consume_to}'" if consume_to else "NULL"
    return [bytes.fromhex(row) for row in query(
        f"SELECT encode(data, 'hex') FROM pg_logical_slot_{function}_binary_changes("
        f"'{slot}', {limit}, NULL, 'proto_version', '1', 'publication_names', 'inventory');"
    )]


def tuple_values(data):
    count, = struct.unpack_from("!H", data)
    cursor = 2
    values = []
    for _ in range(count):
        kind = data[cursor:cursor + 1]
        cursor += 1
        if kind == b"n":
            values.append(None)
        elif kind == b"t":
            length, = struct.unpack_from("!I", data, cursor)
            cursor += 4
            values.append(data[cursor:cursor + length].decode())
            cursor += length
        else:
            raise ValueError(f"unexpected field kind {kind!r}")
    assert cursor == len(data) and len(values) == 2
    return values


def transaction(records, relation_oid):
    # A single publication with fixed primary keys and two non-null columns.
    assert records[0][:1] == b"B" and records[-1][:1] == b"C"
    changes = []
    for record in records[1:-1]:
        tag = record[:1]
        assert int.from_bytes(record[1:5], "big") == relation_oid
        if tag == b"R":
            continue
        assert (tag, record[5:6]) in [(b"U", b"N"), (b"I", b"N"), (b"D", b"K")]
        key, qty = tuple_values(record[6:])
        changes.append([key, None if tag == b"D" else int(qty)])
    end, = struct.unpack_from("!Q", records[-1], 10)
    return end, changes


def apply(path, end, changes, stop):
    # A fixed-width unsigned hex string preserves PostgreSQL LSN order in SQLite.
    db = sqlite3.connect(path)
    with db:
        db.execute("BEGIN IMMEDIATE")
        pos, = db.execute("SELECT pos FROM progress").fetchone()
        if f"{end:016X}" <= pos:
            return
        for key, qty in changes:
            if qty is None:
                db.execute("DELETE FROM stock WHERE sku=?", (key,))
            else:
                db.execute("INSERT OR REPLACE INTO stock VALUES (?,?)", (key, qty))
            if stop == "mid":
                os._exit(73)
        db.execute("UPDATE progress SET pos=?, applied=applied+1", (f"{end:016X}",))
    if stop == "after":
        os._exit(74)
    db.close()


def sink_state(path):
    with contextlib.closing(sqlite3.connect(path)) as db:
        return (db.execute("SELECT sku, qty FROM stock ORDER BY sku").fetchall(),
                db.execute("SELECT pos, applied FROM progress").fetchone())


def inventory(lines):
    return [(sku, int(qty)) for sku, qty in (row.split("|") for row in lines)]


def run(root, writer):
    writer("CREATE TABLE stock(sku text PRIMARY KEY, qty int NOT NULL);"
           "INSERT INTO stock VALUES ('A', 10), ('B', 7);"
           "CREATE PUBLICATION inventory FOR TABLE stock;")
    oid = int(writer("SELECT 'stock'::regclass::oid;")[0])
    with session(replication=True) as export, session() as reader:
        descriptor, = export("CREATE_REPLICATION_SLOT stock_slot LOGICAL pgoutput (SNAPSHOT 'export');")
        _, cut, snapshot, _ = descriptor.split("|")
        reader("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY;")
        reader(f"SET TRANSACTION SNAPSHOT '{snapshot}';")
        first = reader("SELECT * FROM stock WHERE sku <= 'A' ORDER BY sku;")
        writer("BEGIN; UPDATE stock SET qty=11 WHERE sku='A'; DELETE FROM stock WHERE sku='B';"
               "INSERT INTO stock VALUES ('C',4); COMMIT;")
        rest = reader("SELECT * FROM stock WHERE sku > 'A' ORDER BY sku;")
        reader("COMMIT;")
    copied = inventory(first + rest)
    truth = inventory(writer("SELECT * FROM stock ORDER BY sku;"))
    assert copied == [('A', 10), ('B', 7)] and truth == [('A', 11), ('C', 4)]

    # Intentionally bad control: establish a fresh slot only after the scan.
    writer("SELECT * FROM pg_create_logical_replication_slot('late_slot', 'pgoutput');")
    assert messages(writer, "late_slot") == [] and copied != truth
    print(f"snapshot={copied} source={truth} late_slot_messages=0", flush=True)

    path = root / "replica.sqlite"
    with contextlib.closing(sqlite3.connect(path)) as db, db:
        db.execute("BEGIN")
        db.execute("CREATE TABLE stock(sku TEXT PRIMARY KEY, qty INTEGER)")
        db.execute("CREATE TABLE progress(pos TEXT NOT NULL, applied INTEGER NOT NULL)")
        db.executemany("INSERT INTO stock VALUES (?, ?)", copied)
        db.execute("INSERT INTO progress VALUES (?,0)", (f"{lsn_number(cut):016X}",))

    end, changes = transaction(messages(writer, "stock_slot"), oid)
    assert end > lsn_number(cut) and changes == [["A", 11], ["B", None], ["C", 4]]
    print(f"paired_point={cut} commit_end={end >> 32:X}/{end & 0xffffffff:X} changes={changes}")
    for fault, status in [("mid", 73), ("after", 74), ("retry", 0)]:
        redelivery = transaction(messages(writer, "stock_slot"), oid)
        assert redelivery == (end, changes)
        child = subprocess.run([sys.executable, __file__, "apply", str(path), fault],
                               input=json.dumps(redelivery), text=True)
        assert child.returncode == status, child.returncode
        rows, (pos, count) = sink_state(path)
        expected = (copied, lsn_number(cut), 0) if fault == "mid" else (truth, end, 1)
        assert (rows, int(pos, 16), count) == expected
        print(f"stop={fault} exit={status} rows={rows} applied={count} pos={pos}")
    end_lsn = f"{end >> 32:X}/{end & 0xffffffff:X}"
    assert transaction(messages(writer, "stock_slot", end_lsn), oid) == (end, changes)
    assert messages(writer, "stock_slot") == []
    print("source acknowledged through durable commit; pending messages=0")


if __name__ == "__main__":
    if sys.argv[1] == "apply":
        commit_end, items = json.load(sys.stdin)
        apply(sys.argv[2], commit_end, items, sys.argv[3])
    else:
        with session() as writer_query:
            run(Path(sys.argv[1]), writer_query)
