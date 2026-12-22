"""Print each table row from driver CSV on stdin. Require whole rows in schedule order."""

import csv
import statistics
import sys

from caps import CALLS, LABELS, schedule

FIELDS = ("block", "slot", "label", "bytes", "calls")


def main(lines):
    planned = [
        (str(block), str(slot), label, str(n), str(CALLS[n]))
        for block, n, order in schedule()
        for slot, label in enumerate(order)
    ]
    runs = {}
    for row in csv.DictReader(lines):
        runs.setdefault(row.get("host", "run"), []).append(row)
    out = []
    for host, rows in runs.items() or [("run", [])]:
        # The driver validates method, size, count, sum and positive `ns` before writing.
        # Because `sum` follows `ns`, a cut inside `ns` leaves `sum` missing.
        cut = any(None in row or None in row.values() for row in rows)
        if cut or [tuple(row.get(field) for field in FIELDS) for row in rows] != planned:
            want = f"{len(planned)} whole rows in schedule order"
            sys.exit(f"{host}: {len(rows)} rows, expected {want}")
        for n in CALLS:
            cuts = {}
            for label in LABELS:
                times = [
                    int(row["ns"]) / CALLS[n]
                    for row in rows
                    if (int(row["bytes"]), row["label"]) == (n, label)
                ]
                # Each entry holds the first quartile, median and third quartile.
                cuts[label] = statistics.quantiles(times, method="inclusive")
            ranked = {label: cuts[label][1] for label in LABELS if label != "repeat"}
            leaders = [label for label in ranked if ranked[label] <= 1.05 * min(ranked.values())]
            pair = cuts["intrinsic"][1], cuts["repeat"][1]
            flag = " (noisy)" if max(pair) - min(pair) > 0.05 * min(pair) else ""
            digits = 2 if n < 100_000 else 0
            text = " | ".join(
                f"{median:.{digits}f} [{low:.{digits}f}, {high:.{digits}f}]"
                for low, median, high in cuts.values()
            )
            out.append(f"| {host} | {n} | {text} | {', '.join(leaders)}{flag} |")
    print("\n".join(out))


if __name__ == "__main__":
    if sys.argv[1:]:
        sys.exit("usage: python3 measurements/summary.py < run.csv")
    main(sys.stdin)
