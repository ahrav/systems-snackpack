"""Run from the topic directory with the path to the optimized binary."""
import csv
import subprocess
import sys
from collections import Counter

binary = sys.argv[1]
arms = ["chunk", "adaptive"]
sizes = {"uniform": (range(32768), range(32768)),
         "one-sided": ([7] * 32768, [7, 7] + list(range(4, 65536, 2))),
         "two-sided": ([7] * 4096, [7] * 256)}
writer = csv.writer(sys.stdout)
writer.writerow("trial workload policy ns pairs checksum rewritten probe_visits stalls peak_rows".split())
for index, (name, (left, right)) in enumerate(sizes.items()):
    left_counts, right_counts = Counter(left), Counter(right)
    expected_pairs = sum(right_counts[k] for k in left)
    expected_sum = (sum((i << 32) * right_counts[k] for i, k in enumerate(left))
                    + sum(i * left_counts[k] for i, k in enumerate(right))) % (1 << 64)
    for trial in range(13):
        for arm in arms[::1 if (trial + index) % 2 == 0 else -1]:
            line = subprocess.check_output([binary, name, arm], text=True)
            row = dict(field.split("=") for field in line.split())
            assert int(row["pairs"]) == expected_pairs
            assert int(row["checksum"]) == expected_sum
            if trial:  # one warm-up for each policy
                writer.writerow([trial, name, arm] + [row[k] for k in
                    "ns pairs checksum rewritten probe_visits stalls peak_rows".split()])
