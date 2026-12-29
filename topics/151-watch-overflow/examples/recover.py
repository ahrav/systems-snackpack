disk = {"live/blue"}
cache = disk.copy()
disk.remove("live/blue")  # Its notification was lost.
print("replay", sorted(cache))

generation, cache = 1, None  # Overflow invalidates the whole instance.
while cache is None:
    start = generation
    candidate = disk.copy()
    if start == 1:
        disk.add("live/green")
        generation += 1  # The owner processes a create before publishing.
    if start == generation:
        cache = candidate
    print(start, "retry" if cache is None else sorted(cache))
assert cache == disk
