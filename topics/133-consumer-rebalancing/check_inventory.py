"""Compare SQL decisions with a projection of the complete event history."""
from contextlib import closing
from itertools import permutations
from sqlite3 import connect
from inventory import initialize, install, attempt, state

# An integer is a grant announcement. A tuple is a worker's (grant, offset).
EVENTS = (7, 8, (7, 40), (7, 41), (8, 40), (8, 40), (8, 41))
STOCK = (10, 15, 12)
DELTA = {40: 5, 41: -3}


def oracle(history):
    # Only callbacks from the owner at their position in history are eligible.
    split = history.index(8) if 8 in history else len(history)
    eligible = [event[1] for i, event in enumerate(history)
                if isinstance(event, tuple) and event[0] == (7 if i < split else 8)]
    # Accepted effects must form the input log as a subsequence, in delivery order.
    count = 0
    if 40 in eligible:
        count = 1 + int(41 in eligible[eligible.index(40) + 1:])
    raw = 10 + sum(DELTA[e[1]] for e in history if isinstance(e, tuple))
    return 8 if 8 in history else 7, 40 + count, STOCK[count], raw


def main():
    histories = set(permutations(EVENTS))
    for history in histories:
        with closing(connect(":memory:")) as db:
            initialize(db)
            for i, event in enumerate(history):
                before = oracle(history[:i])
                after = oracle(history[:i + 1])
                if isinstance(event, int):
                    changed = install(db, event)
                    expected = after[0] != before[0]
                else:
                    token, offset = event
                    changed = attempt(db, token, offset, DELTA[offset])
                    expected = after[1] != before[1]
                if changed != expected or state(db) != after:
                    raise AssertionError((history[:i + 1], changed, expected, state(db), after))
    print(f"{len(histories)} SQL histories, {len(histories) * len(EVENTS)} prefixes matched")


if __name__ == "__main__":
    main()
