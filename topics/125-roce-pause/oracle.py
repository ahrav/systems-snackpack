"""Compare both Rust traces with a closed-form schedule for one finite pause."""
import ast
import itertools
import subprocess
import sys


def expected(word, release, split):
    if split:
        # The first release slots can only serve F. After release, the
        # surviving frames are eligible together and keep arrival order.
        early = [i for i, dest in enumerate(word) if dest == "F"][:release]
        early_set = set(early)
        late = (i for i in range(len(word)) if i not in early_set)
        return list(enumerate(early)) + list(enumerate(late, release))
    first_hot = word.find("H")
    gap = max(0, release - first_hot) if first_hot >= 0 else 0
    return [(i + (gap if i >= first_hot else 0), i) for i in range(len(word))]


def main():
    cases = [("".join(chars), tick)
             for n in range(9)
             for chars in itertools.product("HF", repeat=n)
             for tick in range(10)]
    fixtures = "".join(f"{word} {tick}\n" for word, tick in cases)
    result = subprocess.run([sys.argv[1], "--batch"], input=fixtures, text=True,
                            capture_output=True, check=True)
    lines = result.stdout.splitlines()
    if len(lines) != 2 * len(cases):
        raise AssertionError("wrong number of schedules")
    for index, (word, release) in enumerate(cases):
        for split in (False, True):
            trace = ast.literal_eval(lines[2 * index + split])
            if trace != expected(word, release, split):
                raise AssertionError((word, release, split, trace))
    print(f"{len(lines)} complete traces matched the closed-form oracle")


if __name__ == "__main__":
    main()
