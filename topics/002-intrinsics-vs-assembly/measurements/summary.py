"""Print each table row from driver CSV on stdin. Require 20 processes per label."""

import csv
import statistics
import sys

from caps import CALLS, LABELS


def main(rows):
    cells = {}
    for row in csv.DictReader(rows):
        cell = row.get("host", "run"), int(row["bytes"]), row["label"]
        cells.setdefault(cell, []).append(int(row["ns"]) / int(row["calls"]))
    lines = []
    for host in dict.fromkeys(host for host, _, _ in cells) or ["run"]:
        for n in CALLS:
            runs = [cells.get((host, n, label), ()) for label in LABELS]
            if any(len(run) != 20 for run in runs):
                sys.exit(f"incomplete run: {host} {n}")
            # Each entry holds the first quartile, median and third quartile.
            cuts = [statistics.quantiles(run, method="inclusive") for run in runs]
            medians = [median for _, median, _ in cuts]
            best = min(medians[:4])
            leaders = [LABELS[i] for i in range(4) if medians[i] <= 1.05 * best]
            noisy = abs(medians[1] - medians[4]) > 0.05 * min(medians[1], medians[4])
            digits = 2 if n < 100_000 else 0
            text = " | ".join(
                f"{median:.{digits}f} [{low:.{digits}f}, {high:.{digits}f}]"
                for low, median, high in cuts
            )
            flag = " (noisy)" if noisy else ""
            lines.append(f"| {host} | {n} | {text} | {', '.join(leaders)}{flag} |")
    print("\n".join(lines))


if __name__ == "__main__":
    main(sys.stdin)
