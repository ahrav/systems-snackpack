"""Run a read on two local worker threads and emit one CSV row per request."""

import argparse
import csv
import random
import sys
from concurrent.futures import ThreadPoolExecutor
from queue import Empty, Queue
from threading import Event
from time import monotonic_ns, sleep

MILLISECOND = 1_000_000
# delay and time to release an occupied worker after cancellation, in ms
POLICIES = {"single": (None, 0), "immediate": (0, 0),
            "delay8": (8, 0), "delay8-lag12": (8, 12)}
FIELDS = ("block", "joint", "policy", "request", "a_ms", "b_ms", "attempts",
          "winner", "latency_ns", "occupied_ns", "last_release_ns")


def serve(name, version, duration, lag, cancel, replies):
    begin = monotonic_ns()
    due = begin + duration * MILLISECOND
    cancelled = cancel.wait(max(0, due - monotonic_ns()) / 1e9)
    if cancelled:
        # Natural completion also releases the worker during cancel propagation.
        sleep(min(max(0, due - monotonic_ns()) / 1e9, lag / 1000))
    else:
        replies.put((name, version))
    end = monotonic_ns()
    return end - begin, end


def attempt(pool, policy, a_ms, b_ms):
    delay, lag = POLICIES[policy]
    cancel = Event()
    replies = Queue()
    start = monotonic_ns()
    jobs = [pool.submit(serve, "A", 17, a_ms, lag, cancel, replies)]
    if delay is None:
        winner, version = replies.get()
    else:
        remaining = max(0, start + delay * MILLISECOND - monotonic_ns())
        try:
            winner, version = replies.get(timeout=remaining / 1e9)
        except Empty:
            jobs.append(pool.submit(serve, "B", 17, b_ms, lag, cancel, replies))
            winner, version = replies.get()
    if version != 17:
        raise ValueError("received an unexpected version")
    accepted = monotonic_ns()
    cancel.set()
    intervals = [job.result() for job in jobs]
    return (len(jobs), winner, accepted - start, sum(w for w, _ in intervals),
            max(end for _, end in intervals) - start)


def workload(joint, seed):
    pairs = []
    for a in range(20):
        for b in range(20):
            slow_b = b == 0 if joint == "independent" else a == 0
            pairs.append((40 if a == 0 else 4, 40 if slow_b else 4))
    random.Random(seed).shuffle(pairs)
    return pairs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("joint", choices=["independent", "shared"])
    parser.add_argument("policy", choices=POLICIES)
    parser.add_argument("block", type=int)
    args = parser.parse_args()
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(FIELDS)
    with ThreadPoolExecutor(max_workers=2) as pool:
        for _ in range(5):
            attempt(pool, "immediate", 4, 4)
        for i, (a, b) in enumerate(workload(args.joint, args.block)):
            obs = attempt(pool, args.policy, a, b)
            writer.writerow((args.block, args.joint, args.policy, i, a, b, *obs))


if __name__ == "__main__":
    main()
