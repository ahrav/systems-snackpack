"""Exercise PostgreSQL Read Committed using a private test cluster."""
import contextlib
import os
from pathlib import Path
import shutil
import subprocess as sp
import tempfile
import time


PSQL = ["psql", "-XqAt", "-v", "ON_ERROR_STOP=1"]


def query(env, sql):
    return sp.check_output(PSQL + ["-c", sql], env=env, text=True, timeout=12).strip()


@contextlib.contextmanager
def cluster():
    with tempfile.TemporaryDirectory(prefix="price135.", dir="/tmp") as temp:
        data = str(Path(temp) / "data")
        env = {**os.environ, "PGHOST": temp, "PGPORT": "55435",
               "PGUSER": "lesson", "PGDATABASE": "postgres", "PGCONNECT_TIMEOUT": "5",
               "PGOPTIONS": "-c statement_timeout=10000"}
        sp.run(["initdb", "-D", data, "-U", "lesson", "-A", "trust", "--no-locale"],
               stdout=sp.DEVNULL, check=True, timeout=35)
        sp.run(["pg_ctl", "-D", data, "-l", temp + "/server.log", "-o",
                f"-c listen_addresses='' -k {temp} -p 55435", "-w", "start"],
               stdout=sp.DEVNULL, check=True, timeout=35)
        try:
            yield env
        finally:
            sp.run(["pg_ctl", "-D", data, "-m", "fast", "-w", "stop"],
                   stdout=sp.DEVNULL, check=True, timeout=35)


def race(env, policy, decision):
    query(env, "TRUNCATE price; INSERT INTO price VALUES(42, 7, 1000, NULL)")
    revision, unit = map(int, query(env, "SELECT rev, unit FROM price WHERE id=42").split("|"))
    expression = "2*unit" if policy == "in-row" else str(unit * 2)
    predicate = f" AND rev={revision}" if policy == "guard" else ""
    statement = f"UPDATE price SET pair={expression} WHERE id=42{predicate} RETURNING pair"
    # Both writers use independent sessions. Observe the lock dependency before releasing it.
    with sp.Popen(PSQL, env=env, stdin=sp.PIPE, stdout=sp.PIPE, text=True) as foreground:
        try:
            foreground.stdin.write("BEGIN; UPDATE price SET unit=1200, rev=8, pair=2400 WHERE id=42;\n"
                                   "SELECT pg_backend_pid();\n")
            foreground.stdin.flush()
            blocker_pid = int(foreground.stdout.readline())
            with sp.Popen(PSQL + ["-c", statement], env={**env, "PGAPPNAME": "backfill135"},
                          stdout=sp.PIPE, text=True) as worker:
                try:
                    deadline = time.monotonic() + 6
                    while query(env, f"SELECT count(*) FROM pg_stat_activity WHERE "
                                     f"application_name='backfill135' AND "
                                     f"{blocker_pid}=ANY(pg_blocking_pids(pid))") != "1":
                        if worker.poll() is not None or time.monotonic() >= deadline:
                            raise RuntimeError("worker lock wait was not observed")
                        time.sleep(0.02)
                    foreground.stdin.write(decision + ";\n\\q\n")
                    foreground.stdin.flush()
                    returned = worker.communicate(timeout=12)[0].strip()
                    if worker.returncode:
                        raise RuntimeError(f"worker exited {worker.returncode}")
                finally:
                    if worker.poll() is None:
                        worker.kill()
            if foreground.wait(timeout=12):
                raise RuntimeError("foreground command failed")
        finally:
            if foreground.poll() is None:
                foreground.kill()
    row = query(env, "SELECT rev, unit, pair FROM price WHERE id=42")
    expected = {
        ("id-only", "COMMIT"): ("2000", "8|1200|2000"),
        ("guard", "COMMIT"): ("", "8|1200|2400"),
        ("in-row", "COMMIT"): ("2400", "8|1200|2400"),
        ("guard", "ROLLBACK"): ("2000", "7|1000|2000"),
    }
    assert (returned, row) == expected[policy, decision], (policy, decision, returned, row)
    print(policy, decision, "lock wait observed; rows changed", int(bool(returned)),
          "final revision|unit|pair", row)


if __name__ == "__main__":
    for binary in ("psql", "pg_ctl", "initdb"):
        if not shutil.which(binary):
            raise SystemExit(f"add the PostgreSQL server and client bin directory to PATH: {binary} missing")
    with cluster() as env:
        isolation = query(env, "SHOW transaction_isolation")
        assert isolation == "read committed", isolation
        print("PostgreSQL", query(env, "SHOW server_version"), isolation)
        query(env, "CREATE TABLE price(id int PRIMARY KEY, rev int, unit int, pair int)")
        for kind, end in (("id-only", "COMMIT"), ("guard", "COMMIT"),
                          ("in-row", "COMMIT"), ("guard", "ROLLBACK")):
            race(env, kind, end)
