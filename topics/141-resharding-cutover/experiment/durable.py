#!/usr/bin/env python3
"""Two SQLite files exercise monotonic cutover and process-exit recovery."""
import json
import multiprocessing
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile


def connect(path):
    db = sqlite3.connect(path, isolation_level=None, timeout=10)
    db.execute('PRAGMA synchronous=FULL')
    return db


def fail(point, selected):
    if point == selected:
        os._exit(73)


def init(root):
    for name, epoch, active, cursor in [('s', 7, 1, 0), ('t', 8, 0, None)]:
        db = connect(root / name)
        db.executescript('''
          CREATE TABLE state(balance INTEGER, epoch INTEGER, active INTEGER,
                             cursor INTEGER, fence INTEGER);
          CREATE TABLE receipts(id TEXT PRIMARY KEY, delta INTEGER, result INTEGER);
          CREATE TABLE changes(pos INTEGER PRIMARY KEY, id TEXT, delta INTEGER, result INTEGER);
        ''')
        db.execute('INSERT INTO state VALUES(100,?,?,?,NULL)', (epoch, active, cursor))
        db.close()


def write(path, epoch, op, delta):
    db = connect(path)
    try:
        db.execute('BEGIN IMMEDIATE')
        value, owner, active, _, _ = db.execute('SELECT * FROM state').fetchone()
        if not active or epoch != owner:
            db.rollback()
            return 'stale'
        previous = db.execute('SELECT delta,result FROM receipts WHERE id=?', (op,)).fetchone()
        if previous is not None:
            db.rollback()
            return previous[1] if previous[0] == delta else 'conflict'
        value += delta
        db.execute('UPDATE state SET balance=?', (value,))
        db.execute('INSERT INTO receipts VALUES(?,?,?)', (op, delta, value))
        db.execute('INSERT INTO changes(id,delta,result) VALUES(?,?,?)', (op, delta, value))
        db.commit()
        return value
    finally:
        db.close()


def snapshot(root, selected=''):
    s, t = connect(root / 's'), connect(root / 't')
    try:
        s.execute('BEGIN')
        value = s.execute('SELECT balance FROM state').fetchone()[0]
        records = s.execute('SELECT * FROM receipts ORDER BY id').fetchall()
        pos = s.execute('SELECT coalesce(max(pos),0) FROM changes').fetchone()[0]
        t.execute('BEGIN IMMEDIATE')
        if t.execute('SELECT cursor FROM state').fetchone()[0] is None:
            t.execute('UPDATE state SET balance=?,cursor=?', (value, pos))
            t.executemany('INSERT INTO receipts VALUES(?,?,?)', records)
            fail('snapshot_before', selected)
            t.commit()
            fail('snapshot_after', selected)
        else:
            t.rollback()
    finally:
        s.close()
        t.close()


def fence(root, selected=''):
    s = connect(root / 's')
    try:
        s.execute('BEGIN IMMEDIATE')
        pos = s.execute('SELECT coalesce(max(pos),0) FROM changes').fetchone()[0]
        s.execute('UPDATE state SET active=0,fence=coalesce(fence,?)', (pos,))
        fail('fence_before', selected)
        s.commit()
        fail('fence_after', selected)
    finally:
        s.close()


def replay(root, selected=''):
    s, t = connect(root / 's'), connect(root / 't')
    try:
        for pos, op, delta, result in s.execute('SELECT * FROM changes ORDER BY pos'):
            t.execute('BEGIN IMMEDIATE')
            _, _, active, cursor, _ = t.execute('SELECT * FROM state').fetchone()
            if active or pos <= cursor:
                t.rollback()
                continue
            assert pos == cursor + 1
            t.execute('UPDATE state SET balance=balance+?', (delta,))
            t.execute('INSERT INTO receipts VALUES(?,?,?)', (op, delta, result))
            assert t.execute('SELECT balance FROM state').fetchone()[0] == result
            fail('replay_data', selected)
            t.execute('UPDATE state SET cursor=?', (pos,))
            fail('replay_cursor', selected)
            t.commit()
            fail('replay_after', selected)
    finally:
        s.close()
        t.close()


def activate(root, selected=''):
    s, t = connect(root / 's'), connect(root / 't')
    try:
        active, final = s.execute('SELECT active,fence FROM state').fetchone()
        assert active == 0 and final is not None
        t.execute('BEGIN IMMEDIATE')
        assert t.execute('SELECT cursor FROM state').fetchone()[0] == final
        t.execute('UPDATE state SET active=1')
        fail('active_before', selected)
        t.commit()
        fail('active_after', selected)
    finally:
        s.close()
        t.close()


def cutover(root, selected=''):
    snapshot(root, selected)
    fence(root, selected)
    replay(root, selected)
    activate(root, selected)


def delayed(root, pipe, unsafe):
    s = connect(root / 's')
    admitted = s.execute('SELECT active FROM state').fetchone()[0]
    s.close()
    pipe.send(admitted)
    assert pipe.recv() == 'continue'
    if unsafe:
        s = connect(root / 's')
        s.execute('UPDATE state SET balance=balance+1000')
        s.close()
        pipe.send('accepted')
    else:
        pipe.send(write(root / 's', 7, 'late', 1000))
    pipe.close()


def check_crashes():
    points = ['snapshot_before', 'snapshot_after', 'fence_before', 'fence_after',
              'replay_data', 'replay_cursor', 'replay_after', 'active_before', 'active_after']
    for point in points:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            init(root)
            assert write(root / 's', 7, 'a', 5) == 105
            if not point.startswith('snapshot'):
                snapshot(root)
            assert write(root / 's', 7, 'b', -2) == 103
            assert write(root / 's', 7, 'c', 7) == 110
            child = subprocess.run([sys.executable, __file__, 'child', directory, point], check=False)
            assert child.returncode == 73, (point, child.returncode)
            cutover(root)
            cutover(root)
            assert write(root / 's', 7, 'late', 1000) == 'stale'
            assert write(root / 't', 7, 'wrong', 1000) == 'stale'
            assert write(root / 't', 8, 'b', -2) == 103
            assert write(root / 't', 8, 'b', -3) == 'conflict'
            assert write(root / 't', 8, 'd', 4) == 114
            cutover(root)
            t = connect(root / 't')
            assert t.execute('SELECT balance,cursor,active FROM state').fetchone() == (114, 3, 1)
            assert t.execute('SELECT count(*) FROM receipts').fetchone()[0] == 4
            t.close()
    return len(points)


def check_delayed_request(unsafe):
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        init(root)
        parent, child = multiprocessing.Pipe()
        process = multiprocessing.Process(target=delayed, args=(root, child, unsafe))
        process.start()
        assert parent.poll(10) and parent.recv() == 1
        cutover(root)
        parent.send('continue')
        assert parent.poll(10)
        result = parent.recv()
        process.join(10)
        assert process.exitcode == 0
        parent.close()
        child.close()
        s, t = connect(root / 's'), connect(root / 't')
        values = [db.execute('SELECT balance FROM state').fetchone()[0] for db in (s, t)]
        s.close()
        t.close()
        assert values == ([1100, 100] if unsafe else [100, 100])
        assert result == ('accepted' if unsafe else 'stale')
        return {'result': result, 'source_target': values}


def main():
    if len(sys.argv) > 1:
        cutover(Path(sys.argv[2]), sys.argv[3])
        raise AssertionError('failpoint was not reached')
    print(json.dumps({'process_exits': check_crashes(),
                      'guarded_delayed_request': check_delayed_request(False),
                      'split_check_counterexample': check_delayed_request(True),
                      'sqlite': sqlite3.sqlite_version}))


if __name__ == '__main__':
    main()
