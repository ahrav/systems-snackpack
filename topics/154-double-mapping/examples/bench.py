"""Fixed schedule. Units are fresh processes. Each A/A control runs direct twice."""
import itertools
import random
import statistics
import subprocess
import sys

methods = ("direct", "vector", "copy")
rng = random.Random(154)


def run(workload, method):
    return float(subprocess.check_output([sys.argv[1], workload, method], text=True))


def beats(a, b):
    return sum(x <= .95 * y for x, y in zip(a, b)) >= 10


for workload in ("aligned", "stream", "wrap"):
    results = {m: [] for m in methods}
    control = [[], []]
    orders = list(itertools.permutations(methods)) * 2
    rng.shuffle(orders)
    for i, order in enumerate(orders):
        position = rng.randrange(4)
        for k in range(4):
            if k == position:
                for side in range(2):
                    control[side].append(run(workload, "direct"))
            if k < 3:
                results[order[k]].append(run(workload, order[k]))
        print("raw", workload, i, "/".join(order), position,
              *(results[m][-1] for m in methods), *(c[-1] for c in control), flush=True)
    bad = beats(*control) or beats(*control[::-1])
    winners = [m for m in methods if all(beats(results[m], results[b])
                                        for b in methods if b != m)]
    print("decision", workload, "invalid" if bad else (winners or ["unresolved"])[0])
    for m, times in results.items():
        q1, med, q3 = statistics.quantiles(times, n=4, method="inclusive")
        print("ns/read", workload, m, "median Q1 Q3", *(round(t, 1) for t in (med, q1, q3)))
