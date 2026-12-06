"""Compare the model with questions and answers from one real glibc call per process."""
import itertools
import socket
import statistics
import struct
import subprocess
import sys
import time
from pathlib import Path

BIN = Path(sys.argv[1])
NAME = "api.example.test"
NAMES = [NAME, NAME + ".shop.svc.cluster.local", NAME + ".svc.cluster.local",
         NAME + ".cluster.local"]
POLICIES = {"search": (5, 0), "bare": (2, 0), "root": (5, 1)}


def question(packet):
    offset = 12
    labels = []
    while packet[offset]:
        size = packet[offset]
        offset += 1
        labels.append(packet[offset:offset + size].decode("ascii"))
        offset += size
    assert packet[offset:offset + 5] == b"\x00\x00\x01\x00\x01"
    return NAMES.index(".".join(labels)), packet[12:offset + 5]


def trial(mask, ndots, rooted, delay=0, drop=False):
    # A new socket for each trial prevents a late reply from reaching the next one.
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as server:
        server.bind(("127.0.0.1", 0))
        server.settimeout(0.01)
        cmd = [BIN / "search", str(server.getsockname()[1]), str(ndots), NAME + "." * rooted]
        with subprocess.Popen(cmd, stdout=subprocess.PIPE, text=True) as client:
            path = ""
            limit = time.monotonic() + 12
            while client.poll() is None:
                if time.monotonic() > limit:
                    client.kill()
                    raise TimeoutError(cmd)
                try:
                    data, addr = server.recvfrom(512)
                except socket.timeout:
                    continue
                idx, q = question(data)
                path += str(idx)
                if drop and len(path) == 1:
                    continue
                found = bool(mask & (1 << idx))
                reply = data[:2] + struct.pack("!5H", 0x8180 if found else 0x8183,
                                                1, int(found), 0, 0) + q
                if found:
                    reply += struct.pack("!HHHIH", 0xc00c, 1, 1, 0, 4)
                    reply += bytes([192, 0, 2, 10 * (1 + idx)])
                if delay:
                    time.sleep(delay)
                server.sendto(reply, addr)
            assert client.returncode == 0, (cmd, path, client.returncode)
            answer, ms = client.stdout.read().split()
            return path, answer, float(ms)


expected = {}
for row in subprocess.check_output([BIN / "model"], text=True).splitlines():
    mask, threshold, absolute, path, answer = row.split()
    key = tuple(map(int, (mask, threshold, absolute)))
    expected[key] = path, answer
assert set(expected) == set(itertools.product(range(16), [1, 2, 3, 5], [0, 1]))
for key, prediction in expected.items():
    observed = trial(*key)
    assert observed[:2] == prediction, (key, observed, prediction)
    print("check", *key, *observed)
print("128 glibc comparisons passed")

for mask, policies in [(1, ["search", "bare", "root"]), (2, ["search", "bare"])]:
    samples = {p: [] for p in policies}
    orders = list(itertools.permutations(policies)) * (1 if mask == 1 else 3)
    for block, order in enumerate([policies] + orders):
        for p in order:
            key = (mask, *POLICIES[p])
            path, answer, ms = trial(*key, delay=0.005)
            assert (path, answer) == expected[key]
            print("sample" if block else "warmup", mask, block, p, path, answer, ms)
            if block:
                samples[p].append(ms)
    for p, values in samples.items():
        print("median/min/max", mask, p, statistics.median(values), min(values), max(values))

for drop in (False, True):
    path, answer, ms = trial(1, 5, 0, drop=drop)
    assert (path, answer) == ("11230" if drop else "1230", "192.0.2.10")
    print("drop-first" if drop else "no-loss", path, answer, ms)
