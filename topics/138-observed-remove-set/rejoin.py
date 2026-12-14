"""Merge full, gap-free snapshots of one saved article."""

def merge(left, right):
    live, seen = left
    other, known = right
    keep = live & other
    keep |= {d for d in live if d[1] > known.get(d[0], 0)}
    keep |= {d for d in other if d[1] > seen.get(d[0], 0)}
    return keep, {w: max(seen.get(w, 0), known.get(w, 0))
                  for w in seen.keys() | known.keys()}


a, c = ("A", 1), ("C", 1)
removed = (set(), {"A": 1})
forgot = (set(), {})
stale = ({a}, {"A": 1})
resaved = ({a, c}, {"A": 1, "C": 1})

if __name__ == "__main__":
    for b in (forgot, removed):
        for snapshot in (stale, resaved):
            live, _ = merge(b, snapshot)
            print(sorted(w + str(n) for w, n in live))
    assert merge(removed, stale) == removed
    assert merge(removed, resaved) == ({c}, {"A": 1, "C": 1})
