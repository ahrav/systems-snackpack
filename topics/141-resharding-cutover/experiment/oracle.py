#!/usr/bin/env python3
"""Compare Rust mutations with a receipt-ledger specification."""
import itertools
import json
import random
import subprocess
import sys
import tempfile

REJECTED, GAP, PROGRESS = -9999, -8888, -7777


def balance(ledger):
    return 100 + sum(delta for _, delta in ledger)


def write(ledger, op, delta):
    for index, (old_op, old_delta) in enumerate(ledger):
        if old_op == op:
            return balance(ledger[:index + 1]) if old_delta == delta else REJECTED
    ledger.append((op, delta))
    return balance(ledger)


def specification(events):
    source, target, final, active = [], None, None, False
    included = set()
    outcomes = []
    for event in events:
        result = REJECTED
        if event in (0, 1, 9, 11):
            op, delta, epoch = {0: (0, 5, 7), 1: (1, -2, 7),
                               9: (0, 6, 7), 11: (3, 9, 8)}[event]
            if final is None and epoch == 7:
                result = write(source, op, delta)
        elif event == 2:
            if target is None:
                target = list(source)
                included = set(range(len(source)))
            result = PROGRESS
        elif event == 3:
            if final is None:
                final = len(source)
            result = PROGRESS
        elif event in (4, 5):
            index = event - 4
            if not active and target is not None and index < len(source):
                if index in included:
                    result = PROGRESS
                elif set(range(index)) <= included:
                    target.append(source[index])
                    included.add(index)
                    result = PROGRESS
                else:
                    result = GAP
        elif event == 6:
            if target is not None and final is not None and included == set(range(final)):
                active, result = True, PROGRESS
        elif event in (7, 8, 10):
            op, delta, epoch = {7: (0, 5, 8), 8: (2, 7, 8), 10: (2, 7, 7)}[event]
            if active and epoch == 8:
                result = write(target, op, delta)
        outcomes.append(result)
    view = [balance(source), -1 if target is None else balance(target),
            len(source), len(included), -1 if final is None else final,
            int(active), len(source), 0 if target is None else len(target)]
    return outcomes, view


def histories():
    yield from itertools.product(range(12), repeat=5)
    yield from itertools.permutations(range(8))
    rng = random.Random(141)
    for _ in range(10000):
        yield tuple(rng.randrange(12) for _ in range(24))


def main(binary):
    with tempfile.TemporaryFile(mode='w+') as inputs, tempfile.TemporaryFile(mode='w+') as output:
        for events in histories():
            inputs.write(' '.join(map(str, events)) + '\n')
        inputs.seek(0)
        subprocess.run([binary], stdin=inputs, stdout=output, check=True)
        output.seek(0)
        count = fields = 0
        for events, line in itertools.zip_longest(histories(), output):
            assert events is not None and line is not None, 'batch length mismatch'
            responses, view = line.strip().split('|')
            actual = ([int(x) for x in responses.split(',') if x],
                      [int(x) for x in view.split(',') if x])
            expected = specification(events)
            assert actual == expected, (events, actual, expected)
            count += 1
            fields += len(events) + 8
    print(json.dumps({'histories': count, 'oracle_field_comparisons': fields,
                      'exhaustive_depth': 5, 'alphabet': 12,
                      'permutations': 40320, 'seeded_long_histories': 10000}))


if __name__ == '__main__':
    main(sys.argv[1])
