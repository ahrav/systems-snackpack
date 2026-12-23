"""Run with PostgreSQL 17 and test_decoding on PATH. Uses a private cluster."""

import os
from pathlib import Path
import subprocess as sp
import tempfile

QUERY = Path(__file__).with_name("slots.sql").read_text()


def check(primary, refresh):
    def sql(statement):
        return sp.check_output(primary + ["-c", statement], text=True).strip()

    def observe(phase):
        print(phase)
        print("slot|type|active|status|safe_bytes|restart|confirmed|gap|span")
        rows = sql(QUERY)
        print(rows)
        return {row[0]: row for row in (line.split("|") for line in rows.splitlines())}

    def consume():
        return int(sql("SELECT count(*) FROM pg_logical_slot_get_changes('billing', NULL, NULL)"))

    print(sql("SHOW server_version"))
    assert sql("SHOW server_version_num").startswith("17")
    sql("CREATE TABLE orders (id integer, payload text)")
    sql("SELECT pg_create_logical_replication_slot('billing', 'test_decoding')")
    sql("SELECT pg_create_logical_replication_slot('analytics', 'test_decoding')")
    sql("SELECT pg_create_physical_replication_slot('unused')")
    start = observe("initial")
    assert start["unused"][5:] == [""] * 4
    # The second session holds a write open while later orders commit.
    with sp.Popen(primary, stdin=sp.PIPE, stdout=sp.PIPE, text=True) as writer:
        writer.stdin.write("BEGIN; INSERT INTO orders VALUES (0, 'early'); SELECT 1;\n")
        writer.stdin.flush()
        assert writer.stdout.readline().strip() == "1"
        for i in range(2):
            sql("INSERT INTO orders SELECT i, repeat('x', 1024) FROM generate_series(1, 2048) i")
            sql("CHECKPOINT")
            assert consume() == 2050  # BEGIN, 2048 inserts and COMMIT
            sample = observe(f"open transaction, batch {i + 1}")
            a = sample["billing"]
            assert a[3] in ("reserved", "extended") and int(a[7]) < 1024
            assert int(a[8]) > (i + 1) * 2**21
            if i == 0:
                first = a
            else:
                assert a[5] == first[5] and int(a[8]) > int(first[8])
        writer.communicate("COMMIT;\n", timeout=10)
        assert writer.returncode == 0
    assert consume() == 3
    for _ in range(3):
        sql("CHECKPOINT")
        consume()
    after = observe("writer committed, decoder ran again")
    assert int(after["billing"][8]) < int(a[8])
    assert int(after["analytics"][8]) >= int(a[8])
    # Switch whole segments to cross the cap without a large data set.
    for step in range(1, 21):
        sql("INSERT INTO orders VALUES (1, 'switch')")
        sql("SELECT pg_switch_wal()")
        consume()
        if refresh and step in (4, 8, 12):
            sql("CHECKPOINT")
            consume()
    before = observe("before final checkpoint")
    assert before["analytics"][3] == "unreserved"
    sql("CHECKPOINT")
    final = observe("after checkpoint")
    assert final["analytics"][3] == "lost"
    if refresh:
        assert final["billing"][3] in ("reserved", "extended")
    else:
        assert before["billing"][3] == "unreserved" and int(before["billing"][7]) < 1024
        assert final["billing"][3] == "lost"
    assert sql("SELECT invalidation_reason FROM pg_replication_slots "
               "WHERE slot_name='analytics'") == "wal_removed"
    print("PASS")


def run(refresh):
    print(f"Intermediate checkpoints: {refresh}")
    # Ignore connection defaults and service files. Never use an existing server.
    for key in list(os.environ):
        if key.startswith("PG"):
            del os.environ[key]
    with tempfile.TemporaryDirectory(dir="/tmp") as tmp:
        data = tmp + "/data"
        sp.run(["initdb", "-D", data, "-U", "lab", "--no-locale", "-A", "trust",
                "--wal-segsize=1"], check=True, stdout=sp.DEVNULL)
        settings = (f"-k {tmp} -h '' -c wal_level=logical -c max_slot_wal_keep_size=16MB"
                    " -c autovacuum=off -c checkpoint_timeout=1h")
        ctl = ["pg_ctl", "-s", "-D", data, "-w"]
        sp.run(ctl + ["-l", tmp + "/server.log", "-o", settings, "start"], check=True)
        try:
            check(["psql", "-XqAt", "-v", "ON_ERROR_STOP=1", "-U", "lab",
                   "-h", tmp, "postgres"], refresh)
        finally:
            sp.run(ctl + ["stop", "-m", "fast"], check=True)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O to enable checks")
    run(False)
    run(True)
