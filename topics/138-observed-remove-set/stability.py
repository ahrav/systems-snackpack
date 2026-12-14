"""Enumerate B's deliveries once A and C have processed B's removal."""
from itertools import permutations

# Each peer sends an acknowledgment on an independent channel and a marker
# through causal broadcast. C broadcast C1 before receiving the removal.
deliveries = ("ack A", "ack C", "marker A", "marker C", "C1")
eligible = early_ack = early_marker = 0
for order in permutations(deliveries):
    pos = order.index
    if pos("marker C") < pos("C1"):
        continue  # Causal delivery at B preserves C's broadcast order.
    eligible += 1
    early_ack += max(pos("ack A"), pos("ack C")) < pos("C1")
    early_marker += max(pos("marker A"), pos("marker C")) < pos("C1")
assert (eligible, early_ack, early_marker) == (60, 10, 0)
print(f"{eligible} orders, both acks before C1: {early_ack}, both markers before C1: {early_marker}")
