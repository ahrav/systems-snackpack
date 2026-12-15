"""Compare aggregate counters with three individually versioned inventory units."""
import subprocess
import sys


def oracle(history):
    # Each token stores its transfer generation and owner; -1 means consumed.
    views = [[(0, 0), (0, 0), (0, 1)] for _ in range(2)]
    messages = [list(v) for v in views]
    accepted = 0
    for step in range(6):
        op = (history >> (3 * step)) & 7
        owner = op % 2
        ok = True
        if op < 4:
            tokens = [k for k, (_, who) in enumerate(views[owner]) if who == owner]
            ok = bool(tokens)
            if ok:
                k = tokens[0]
                generation, _ = views[owner][k]
                views[owner][k] = (generation + 1, -1 if op < 2 else 1 - owner)
        elif op < 6:
            messages[owner] = list(views[owner])
        else:
            peer = 1 - owner
            views[peer] = [max(x, y) for x, y in zip(views[peer], messages[owner])]
        accepted |= int(ok) << step
    global_tokens = [max(x, y) for x, y in zip(*views)]
    rights = [sum(who == i for _, who in views[i]) for i in range(2)]
    stock = sum(who != -1 for _, who in global_tokens)
    assert sum(rights) <= stock <= 3
    return (accepted, *rights, stock)


def main():
    with subprocess.Popen([sys.argv[1]], stdout=subprocess.PIPE, text=True) as process:
        for history in range(8 ** 6):
            actual = tuple(map(int, process.stdout.readline().split()))
            expected = oracle(history)
            assert actual == expected, (history, actual, expected)
        assert process.stdout.read() == ''
        assert process.wait() == 0
    print('oracle: 262144 histories, 1048576 field comparisons passed')


if __name__ == '__main__':
    main()
