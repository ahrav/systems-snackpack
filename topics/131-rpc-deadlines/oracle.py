"""Check the arithmetic model using a clock that advances one millisecond at a time."""
import itertools
import subprocess
import sys


def replay(case):
    parent, send, reserve, cap, wire, queue, work, notice, chunk = case
    # Count milliseconds available to lend, before the reserved end of the call.
    offer = sum(1 for tick in range(send, parent) if tick + reserve < parent)
    offer = min(offer, cap)
    if offer == 0:
        return (0, 0, send, "skip")
    ttl = offer
    now = send + wire
    for _ in range(queue):
        ttl -= 1
        now += 1
    done = 0
    while True:
        if ttl <= 0 or now >= notice:
            expiry = send + wire + offer
            reason = "cancel" if notice < expiry and now >= notice else "expired"
            return offer, int(done > 0), now, reason
        if done == work:
            return offer, int(done > 0), now, "ok"
        for _ in range(min(chunk, work - done)):
            now += 1
            done += 1
            ttl -= 1


def main(binary):
    cases = list(itertools.product((0, 7, 13), (0, 5, 9), (0, 3), (0, 4, 99),
                                   (0, 2), (0, 4, 7), (0, 1, 7, 15),
                                   (0, 4, 7, 9, 16, 99), (1, 4, 8)))
    cases.append((120, 50, 10, 80, 0, 15, 90, 82, 8))
    data = "".join(" ".join(map(str, case)) + "\n" for case in cases)
    rows = subprocess.check_output([binary, "--batch"], input=data, text=True).splitlines()
    assert len(rows) == len(cases)
    for case, row in zip(cases, rows):
        expected = " ".join(map(str, replay(case)))
        if expected != row:
            raise AssertionError((case, expected, row))
    print(f"oracle matched {len(cases)} schedules")


if __name__ == "__main__":
    main(sys.argv[1])
