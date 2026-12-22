"""Summarize one or more compare.py CSVs. Give each host one file per series."""

import csv
import statistics as s
import sys

from compare import EXPECTED, METHODS


def spread(values):
    low, _, high = s.quantiles(values, method="inclusive")
    return f"{s.median(values):.3f} [{low:.3f}, {high:.3f}]"


def report(path):
    with open(path, newline="") as src:
        rows = list(csv.DictReader(src))
    assert len(rows) == 72 and len({r["host"] for r in rows}) == 1
    print(rows[0]["host"], "ns/row, median [Q1, Q3]")
    for pattern, expected in EXPECTED.items():
        samples = {}
        for row in rows:
            if row["pattern"] != pattern:
                continue
            pair = int(row["pair"])
            method = row["method"]
            assert METHODS.index(method) == (pair + int(row["order"])) % 2
            assert (int(row["selected"]), int(row["total"])) == expected
            assert int(row["passes"]) == 32 and int(row["ns"]) > 0
            samples[pair, method] = int(row["ns"]) / (655360 * 32)
        a, b = ([samples[i, m] for i in range(12)] for m in METHODS)
        ratios = [x / y for x, y in zip(a, b)]
        winner = "tie"
        for name, costs in [("gated", ratios), ("weighted", [1/r for r in ratios])]:
            if s.median(costs) <= 0.95 and sum(c < 1 for c in costs) >= 10:
                winner = name
        print(pattern, spread(a), spread(b), "gated/weighted", spread(ratios),
              "gated wins", sum(r < 1 for r in ratios), "decision", winner)


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        report(arg)
