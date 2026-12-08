"""Check the workload and report each fresh process separately."""

from collections import Counter, defaultdict
import csv
from math import ceil
import sys

from replay import POLICIES, workload


def summarize(source, out):
    groups = defaultdict(list)
    for row in csv.DictReader(source):
        groups[(int(row["block"]), row["joint"], row["policy"])].append(row)
    expected = {(b, j, p) for b in range(1, 5)
                for j in ("independent", "shared") for p in POLICIES}
    if set(groups) != expected:
        raise ValueError("incomplete experiment")
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow(["block", "joint", "policy", "successes", "attempts", "b_wins",
                     "misses_20ms", "p99_ms", "worker_ms_per_success"])
    for (block, joint, policy), rows in sorted(groups.items()):
        pairs = [(int(r["a_ms"]), int(r["b_ms"])) for r in rows]
        if pairs != workload(joint, block) or [int(r["request"]) for r in rows] != list(range(400)):
            raise ValueError("request trace differs across policies")
        expected_pairs = {(4, 4): 380, (40, 40): 20} if joint == "shared" else {
            (4, 4): 361, (4, 40): 19, (40, 4): 19, (40, 40): 1}
        if Counter(pairs) != expected_pairs:
            raise ValueError("incorrect joint distribution")
        for row in rows:
            n = int(row["attempts"])
            if n not in (1, 2) or (policy == "single" and n != 1):
                raise ValueError("incorrect attempt count")
            if row["winner"] not in ("A", "B") or (row["winner"] == "B" and n != 2):
                raise ValueError("invalid winner")
        times = sorted(int(r["latency_ns"]) / 1e6 for r in rows)
        work_ms = sum(int(r["occupied_ns"]) for r in rows) / 1e6
        writer.writerow([block, joint, policy, len(rows), sum(int(r["attempts"]) for r in rows),
                         sum(r["winner"] == "B" for r in rows), sum(t > 20 for t in times),
                         f"{times[ceil(.99 * len(rows)) - 1]:.4f}", f"{work_ms / len(rows):.4f}"])


if __name__ == "__main__":
    with open(sys.argv[1], newline="") as source:
        summarize(source, sys.stdout)
