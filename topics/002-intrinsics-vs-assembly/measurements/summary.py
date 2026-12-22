"""Print each table row from driver CSV. Require every run to match the schedule."""

import csv
import fileinput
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
        if [tuple(row.get(field) for field in FIELDS) for row in rows] != planned:
            sys.exit(f"{host}: {len(rows)} rows differ from the {len(planned)}-row schedule")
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
    with fileinput.input() as source:
        main(source)
