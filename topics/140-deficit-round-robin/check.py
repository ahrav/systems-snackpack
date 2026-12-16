#!/usr/bin/env python3
"""Independent batch oracle: sort departures by cumulative-cost round."""
import itertools
import json
import subprocess
import sys
from collections import deque


def serve(jobs, quantum):
    assert len(jobs) == len(quantum)
    assert all(q > 0 for q in quantum)
    assert all(c > 0 for row in jobs for c in row)
    queues = [deque(row) for row in jobs]
    active = deque(i for i, row in enumerate(queues) if row)
    deficit = [0] * len(queues)
    order = []
    while active:
        i = active.popleft()
        deficit[i] += quantum[i]
        while queues[i] and queues[i][0] <= deficit[i]:
            cost = queues[i].popleft()
            deficit[i] -= cost
            order.append((i, cost))
        if queues[i]:
            active.append(i)
        else:
            deficit[i] = 0
    return order, deficit


def oracle(jobs, quantum):
    events = []
    for i, row in enumerate(jobs):
        prefix = 0
        for index, cost in enumerate(row):
            prefix += cost
            events.append(((prefix + quantum[i] - 1) // quantum[i], i, index, cost))
    return [(i, c) for _, i, _, c in sorted(events)]


def check(binary):
    rows = [p for n in range(4) for p in itertools.product((1, 2, 5), repeat=n)]
    inputs, expected = [], []
    for quanta in itertools.product(range(1, 5), repeat=2):
        for jobs in itertools.product(rows, repeat=2):
            inputs.append(','.join(map(str, quanta)) + '|' + ';'.join(','.join(map(str, r)) for r in jobs))
            want = oracle(jobs, quanta)
            assert serve(jobs, quanta)[0] == want
            expected.append(';'.join(f'{i},{c}' for i, c in want))
    got = subprocess.run([binary, 'trace'], input='\n'.join(inputs)+'\n', text=True, capture_output=True, check=True).stdout.splitlines()
    assert len(got) == len(expected)
    for source, want, actual in zip(inputs, expected, got):
        assert actual == want, (source, want, actual)
    print(json.dumps({'oracle_cases': len(inputs), 'departures': sum(x.count(';') + bool(x) for x in got)}))


def service_metrics():
    # Queues stay backlogged throughout the first 600000 charged units.
    jobs = [[500] * 10000, [1500] * 10000]
    rows = []
    for policy in ('rr', '500', '1500', '6000'):
        order = ([(i, jobs[i][k]) for k in range(10000) for i in range(2)]
                 if policy == 'rr' else oracle(jobs, [int(policy)] * 2))
        sent, last, gaps, first = [0, 0], [0, 0], [[], []], [None, None]
        clock = 0
        for i, c in order:
            if clock + c > 600000:
                break
            clock += c
            sent[i] += c
            gaps[i].append(clock - last[i])
            last[i] = clock
            if first[i] is None:
                first[i] = clock
        assert clock == 600000
        rows.append({'policy': policy, 'bytes': sent, 'first_completion_bytes': first,
                     'max_intercompletion_bytes': [max(g) for g in gaps],
                     'model_rate_bytes_per_us': 1000})
    print(json.dumps(rows, indent=2))


if __name__ == '__main__':
    if len(sys.argv) > 1:
        check(sys.argv[1])
        service_metrics()
    else:
        order, deficit = serve([[500]*6, [1500]*2], [1500, 1500])
        print('order:', ''.join('AB'[i] for i, _ in order))
        print('bytes:', [sum(c for i, c in order if i == t) for t in range(2)])
        print('final deficit:', deficit)
