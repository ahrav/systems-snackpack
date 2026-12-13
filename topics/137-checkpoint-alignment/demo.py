a, b = [10, 7], [3, 5, 2]
replay = a[1:] + b[2:]
for name, saved, channel in [
    ("aligned", 18, []),
    ("unaligned", 10, [3, 5]),
    ("lost B", 10, []),
    ("counted A twice", 25, []),
]:
    total = saved + sum(channel) + sum(replay)
    print(name, total, total - sum(a + b))
