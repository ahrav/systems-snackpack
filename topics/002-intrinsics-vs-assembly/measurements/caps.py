"""Run 20 balanced blocks per size and check every process against a byte table."""

import csv
import random
import subprocess
import sys

LABELS = ("plain", "intrinsic", "separate", "fused", "repeat")
CALLS = {16: 4_000_000, 4099: 50_000, 262144: 1024}


def schedule():
    rng = random.Random(20261221)
    # Five rotations and their reversals balance position and adjacent pairs.
    for cycle in range(2):
        jobs = []
        for n in CALLS:
            for rotation in range(5):
                order = [LABELS[(rotation + i) % 5] for i in (0, 1, 4, 2, 3)]
                jobs.extend([(n, order), (n, order[::-1])])
        rng.shuffle(jobs)
        for i, (n, order) in enumerate(jobs):
            yield cycle * len(jobs) + i, n, order


def main(binary):
    table = bytes(range(181)) + bytes([180]) * 75
    sums = {n: sum(table[(73 * i + 19) % 256] for i in range(n)) for n in CALLS}
    out = csv.writer(sys.stdout, lineterminator="\n")
    out.writerow(("block", "slot", "label", "method", "bytes", "calls", "ns", "sum"))
    for block, n, order in schedule():
        for slot, label in enumerate(order):
            method = "intrinsic" if label == "repeat" else label
            cmd = [binary, method, str(n), str(CALLS[n])]
            line = subprocess.check_output(cmd, text=True, timeout=30).strip()
            name, size, reps, ns, total = line.split(",")
            if [name, size, reps] != cmd[1:] or int(total) != sums[n] or int(ns) <= 0:
                raise ValueError(line)
            out.writerow((block, slot, label, name, size, reps, ns, total))
            sys.stdout.flush()


if __name__ == "__main__":
    main(sys.argv[1])
