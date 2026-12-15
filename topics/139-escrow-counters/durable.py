"""SQLite owner accounting: transaction crashes, retries, and concurrent callers.

Uses a local database per owner, synchronous=FULL, and DELETE journaling.
Process exits test application crash points. Hardware power loss is outside scope.
"""
import itertools
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile


def connect(path):
    db = sqlite3.connect(str(path), timeout=10, isolation_level=None)
    db.execute('PRAGMA synchronous=FULL')
    return db


def init(path, rights):
    with connect(path) as db:
        db.execute('PRAGMA journal_mode=DELETE')
        db.execute('CREATE TABLE counters (initial INTEGER, incoming INTEGER, outgoing INTEGER, spent INTEGER)')
        db.execute('INSERT INTO counters VALUES (?,0,0,0)', (rights,))
        db.execute('CREATE TABLE requests (id TEXT PRIMARY KEY, kind TEXT, amount INTEGER, accepted INTEGER)')


def counters(path):
    with connect(path) as db:
        return db.execute('SELECT * FROM counters').fetchone()


def rights(path):
    initial, incoming, outgoing, spent = counters(path)
    return initial + incoming - outgoing - spent


def stop(point, selected):
    if point == selected:
        os._exit(73)


def mutate(path, request, kind, amount, crash=-1):
    assert kind in ('spent', 'outgoing') and 0 <= amount <= 10
    with connect(path) as db:
        db.execute('BEGIN IMMEDIATE')
        stop(0, crash)
        old = db.execute('SELECT kind,amount,accepted FROM requests WHERE id=?', (request,)).fetchone()
        if old:
            if old[:2] != (kind, amount):
                raise ValueError('request identity reused with a different payload')
            db.execute('COMMIT')
            return bool(old[2])
        initial, incoming, outgoing, spent = db.execute('SELECT * FROM counters').fetchone()
        accepted = initial + incoming - outgoing - spent >= amount
        if accepted:
            db.execute(f'UPDATE counters SET {kind}={kind}+?', (amount,))
        stop(1, crash)
        db.execute('INSERT INTO requests VALUES (?,?,?,?)', (request, kind, amount, int(accepted)))
        stop(2, crash)
        db.execute('COMMIT')
        stop(3, crash)
        return accepted


def receive(path, cumulative, crash=-1):
    assert 0 <= cumulative <= 10
    with connect(path) as db:
        db.execute('BEGIN IMMEDIATE')
        stop(0, crash)
        db.execute('UPDATE counters SET incoming=max(incoming,?)', (cumulative,))
        stop(1, crash)
        db.execute('COMMIT')
        stop(2, crash)


def child(args):
    mode, path, *rest = args
    if mode == 'mutate':
        request, kind, amount, crash = rest
        mutate(path, request, kind, int(amount), int(crash))
    elif mode == 'receive':
        cumulative, crash = map(int, rest)
        receive(path, cumulative, crash)
    elif mode == 'publish_early':
        peer = rest[0]
        with connect(path) as db:
            db.execute('BEGIN IMMEDIATE')
            db.execute('UPDATE counters SET outgoing=2')
            receive(peer, 2)
            os._exit(73)
    elif mode == 'race':
        request, = rest
        print('ready', flush=True)
        sys.stdin.readline()
        print(int(mutate(path, request, 'spent', 1)), flush=True)
    elif mode == 'unsafe_race':
        with connect(path) as db:
            available = rights(path)
            print('ready', flush=True)
            sys.stdin.readline()
            if available >= 1:
                db.execute('UPDATE counters SET spent=spent+1')
            print(int(available >= 1), flush=True)
    else:
        raise ValueError(mode)


def crash_child(*args):
    result = subprocess.run([sys.executable, __file__, *map(str, args)], check=False)
    assert result.returncode == 73, result.returncode


def race(path, unsafe=False):
    processes = [subprocess.Popen(
        [sys.executable, __file__, 'unsafe_race' if unsafe else 'race', str(path), str(i)],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) for i in range(2)]
    for process in processes:
        assert process.stdout.readline().strip() == 'ready'
    for process in processes:
        process.stdin.write('go\n')
        process.stdin.flush()
    accepted = []
    for process in processes:
        accepted.append(int(process.stdout.readline()))
        assert process.wait(timeout=15) == 0
    return sum(accepted)


def run():
    crashes = 0
    with tempfile.TemporaryDirectory(prefix='escrow-139-') as temporary:
        root = Path(temporary)
        for kind in ('spent', 'outgoing'):
            for point in range(4):
                path = root / f'{kind}-{point}.db'
                init(path, 2)
                crash_child('mutate', path, 'r1', kind, 2, point)
                crashes += 1
                before = counters(path)
                slot = 3 if kind == 'spent' else 2
                assert before[slot] == (2 if point == 3 else 0), before
                assert mutate(path, 'r1', kind, 2)
                assert mutate(path, 'r1', kind, 2)
                assert counters(path)[slot] == 2 and rights(path) == 0
                try:
                    mutate(path, 'r1', kind, 1)
                except ValueError:
                    pass
                else:
                    raise AssertionError('payload mismatch accepted')
                with connect(path) as db:
                    assert db.execute('SELECT count(*) FROM requests').fetchone()[0] == 1
                if kind == 'outgoing':
                    peer = root / f'peer-{point}.db'
                    init(peer, 0)
                    for value in (2, 0, 2, 1, 2):
                        receive(peer, value)
                    assert rights(peer) == 2
                    assert mutate(peer, 'sale', 'spent', 2)
                    receive(peer, 2)
                    assert rights(peer) == 0
        for point in range(3):
            path = root / f'receiver-{point}.db'
            init(path, 0)
            crash_child('receive', path, 2, point)
            crashes += 1
            assert counters(path)[1] == (2 if point == 2 else 0)
            receive(path, 2)
            receive(path, 2)
            assert rights(path) == 2
        for index, order in enumerate(sorted(set(itertools.permutations((0, 1, 2, 2))))):
            path = root / f'order-{index}.db'
            init(path, 0)
            for cumulative in order:
                receive(path, cumulative)
            assert rights(path) == 2
        safe = root / 'safe-race.db'
        init(safe, 1)
        assert race(safe) == 1 and rights(safe) == 0
        unsafe = root / 'unsafe-race.db'
        init(unsafe, 1)
        assert race(unsafe, unsafe=True) == 2 and rights(unsafe) == -1
        sender, receiver = root / 'early-a.db', root / 'early-b.db'
        init(sender, 2)
        init(receiver, 0)
        crash_child('publish_early', sender, receiver)
        crashes += 1
        assert rights(sender) + rights(receiver) == 4
    print(json.dumps({
        'process_exits': crashes, 'delivery_orders': 12,
        'safe_race_accepted': 1, 'unsafe_race_accepted': 2,
        'early_publish_rights': 4, 'early_publish_supply': 2,
        'retry_and_payload_checks': 'passed',
    }, sort_keys=True))


if __name__ == '__main__':
    if len(sys.argv) > 1:
        child(sys.argv[1:])
    else:
        run()
