"""Build both variants with rustc 1.93.1. Save raw process rows and assembly."""
import csv
import hashlib
import itertools
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve()
OUT.mkdir(parents=True, exist_ok=False)
MODES = ["scalar", "loop", "repeat", "prefilter", "exact", "simd", "word", "check"]
CASES = {"short": 2, "tail": 5, "sparse": 257, "spaced": 8193, "cluster": 8193}
rng = random.Random(20261220)


def build(name, *flags):
    lib = OUT / ("lib" + name + ".rlib")
    binary = OUT / name
    cc = ["rustc", "+1.93.1", "--edition=2024", "-O", "-Ctarget-cpu=native", *flags]
    crate = "systems_snackpack_topic_001"
    subprocess.run(cc + ["--crate-name", crate, "--crate-type=rlib", "src/lib.rs",
                        f"--emit=link={lib},asm={binary}.s"], cwd=ROOT, check=True)
    subprocess.run(cc + ["examples/scan.rs", "--extern", f"{crate}={lib}",
                        "-o", binary], cwd=ROOT, check=True)
    print(name, hashlib.sha256(binary.read_bytes()).hexdigest(), flush=True)


def schedule():
    # Each label occupies each position twice per workload. Each ordered
    # neighboring pair also occurs twice. One child handles one timed batch.
    for cycle in range(2):
        blocks = list(itertools.product(CASES, range(8)))
        rng.shuffle(blocks)
        for case, shift in blocks:
            for pos, delta in enumerate([0, 1, 7, 2, 6, 3, 5, 4]):
                yield case, 8 * cycle + shift, pos, MODES[(shift + delta) % 8]


if hasattr(os, "sched_getaffinity"):
    cpu = sorted(os.sched_getaffinity(0))[-2:][0]
    os.sched_setaffinity(0, {cpu})
    print("cpu", cpu)
build("native")
build("novec", "-Cno-vectorize-loops", "-Cno-vectorize-slp")
samples = {(case, mode): [] for case in CASES for mode in MODES}
with (OUT / "raw.csv").open("w", newline="") as f:
    rows = csv.writer(f)
    rows.writerow("case block position method bytes calls count checksum ns".split())
    for case, block, pos, mode in schedule():
        binary = "novec" if mode in ("scalar", "word", "check") else "native"
        method = {"scalar": "loop", "repeat": "loop", "word": "exact",
                  "check": "prefilter"}.get(mode, mode)
        result = subprocess.check_output([OUT / binary, method, case], text=True, timeout=30)
        size, calls, count, total, ns = map(int, result.split(","))
        rows.writerow([case, block, pos, mode, size, calls, count, total, ns])
        f.flush()
        if count != CASES[case] or total != calls * count or ns <= 0:
            raise ValueError(result)
        samples[case, mode].append(ns / calls)
print("ns/call    median      Q1      Q3")
for (case, mode), values in samples.items():
    q1, med, q3 = statistics.quantiles(values, method="inclusive")
    print(f"{case:8} {mode:10} {med:9.2f} {q1:9.2f} {q3:9.2f}")
