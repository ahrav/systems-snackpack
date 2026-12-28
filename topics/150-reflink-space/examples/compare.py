"""Run from a reflink-enabled XFS directory with the xfs executable."""
import itertools
import random
import subprocess

arms = ('lazy', 'early', 'copy')
loads = ('small', 'full')
rng = random.Random(150)
orders = {}
for load in loads:
    orders[load] = list(itertools.permutations(arms)) * 3
    rng.shuffle(orders[load])

print('block,workload,position,method,setup_ns,write_ns,total_ns', flush=True)
for i in range(18):
    for load in loads[::1 if i % 2 == 0 else -1]:
        for pos, arm in enumerate(orders[load][i]):
            values = subprocess.check_output(['./xfs', arm, load], text=True).strip()
            setup, write, total = map(int, values.split(','))
            if min(setup, write) <= 0 or setup + write != total:
                raise ValueError(values)
            print(i, load, pos, arm, values, sep=',', flush=True)
