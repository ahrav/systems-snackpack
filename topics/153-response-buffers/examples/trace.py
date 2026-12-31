slot = 16 * 1024
live = {}

def reserve(key):
    if len(live) == 3 or sum(k[0] == key[0] for k in live) == 2:
        return False
    live[key] = memoryview(bytearray(slot))
    return True

def show():
    print(*sorted(live), len(live) * slot // 1024, "KiB")

for key in ("A1", "A2", "B1"):
    if not reserve(key): raise RuntimeError(key)
live["A1"] = live["A1"][-1:]
assert len(live["A1"]) == 1 and len(live["A1"].obj) == slot
if reserve("B2"): raise RuntimeError("overflow")
show()
del live["A2"]    # Reset drops the queue's reference.
show()
if not reserve("B2"): raise RuntimeError("B2")
show()
del live["A1"]    # Writer releases its final view.
show()
