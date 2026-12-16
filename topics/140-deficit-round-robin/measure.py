#!/usr/bin/env python3
"""Six balanced fresh-process trials per policy/workload, plus warmups."""
import json
import os
import platform
import subprocess
import sys

binary = os.path.abspath(sys.argv[1])
policies = ['rr', '500', '1500', '6000']
prefix = []
if sys.platform == 'linux':
    cpu = min(os.sched_getaffinity(0))
    prefix = ['taskset', '-c', str(cpu)]
print(json.dumps({'host': platform.node(), 'platform': platform.platform(), 'machine': platform.machine(), 'affinity_command': prefix}), flush=True)
for workload in ['equal', 'unequal', 'variable']:
    for p in policies:
        subprocess.run(prefix + [binary, workload, p], check=True, stdout=subprocess.DEVNULL)
    for trial in range(6):
        order = policies if trial % 2 == 0 else list(reversed(policies))
        for p in order:
            result = json.loads(subprocess.check_output(prefix + [binary, workload, p], text=True))
            result['trial'] = trial
            print(json.dumps(result), flush=True)
