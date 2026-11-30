"""Check the Rust ledger against an event-order specification, using Python 3."""
import itertools
import subprocess
import sys


def expected(trace):
    # A valid delivery follows both successes and the admission cutoff.
    # 'e' replaces 'a' in fault schedules, so no release can qualify.
    releases = [i for i, event in enumerate(trace)
                if event == "r" and all(x in trace[:i] for x in "abc")]
    ready_at = max(trace.index("l"), min(releases, default=len(trace)))
    return "".join("1" if i >= ready_at else "0" for i in range(len(trace)))


def main(executable):
    for events in ("abclrsr", "ebclrsr"):
        traces = sorted({"".join(p) for p in itertools.permutations(events)})
        result = subprocess.run([executable, "--stdin"], input="\n".join(traces) + "\n",
                                text=True, capture_output=True, check=True)
        rows = result.stdout.splitlines()
        assert len(rows) == len(traces)
        decisions = 0
        for trace, actual in zip(traces, rows):
            assert actual == expected(trace), (trace, actual, expected(trace))
            decisions += len(actual)
        print(events, len(traces), "schedules,", decisions, "prefix decisions")


if __name__ == "__main__":
    main(sys.argv[1])
