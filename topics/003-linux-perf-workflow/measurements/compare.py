"""Run from the directory containing the price binary. Pin this driver on Linux."""

import csv
import subprocess
import sys

EXPECTED = {"quiet": (10240, 336575859), "mixed": (41919, 1373902150),
            "busy": (327770, 10740401763)}
PATTERNS = list(EXPECTED)
METHODS = ["gated", "weighted"]


def compare(host):
    out = csv.writer(sys.stdout, lineterminator="\n")
    out.writerow(["host", "pair", "order", "method", "pattern", "passes",
                  "selected", "total", "ns"])
    for pair in range(12):
        k = pair % 3
        for pattern in PATTERNS[k:] + PATTERNS[:k]:
            order = METHODS if pair % 2 == 0 else METHODS[::-1]
            for pos, method in enumerate(order):
                args = [method, pattern, "32"]
                row = subprocess.check_output(["./price", *args], text=True).strip().split(",")
                if (len(row) != 6 or row[:3] != args or
                        tuple(map(int, row[3:5])) != EXPECTED[pattern] or int(row[5]) <= 0):
                    raise ValueError(row)
                out.writerow([host, pair, pos, *row])


if __name__ == "__main__":
    compare(sys.argv[1])
