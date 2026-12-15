"""Two-owner escrow example. One serialized writer per owner is required."""
from copy import deepcopy


class Replica:
    def __init__(self, owner, initial=(6, 4)):
        self.owner, self.initial = owner, tuple(initial)
        self.sent = [[0, 0], [0, 0]]
        self.spent = [0, 0]

    def rights(self):
        i, j = self.owner, 1 - self.owner
        return self.initial[i] + self.sent[j][i] - self.sent[i][j] - self.spent[i]

    def spend(self, amount):
        assert amount >= 0
        if self.rights() < amount:
            return False
        self.spent[self.owner] += amount
        return True

    def transfer(self, amount):
        assert amount >= 0
        if self.rights() < amount:
            return False
        self.sent[self.owner][1 - self.owner] += amount
        return True

    def merge(self, other):
        assert self.initial == other.initial
        self.spent = [max(a, b) for a, b in zip(self.spent, other.spent)]
        self.sent = [[max(a, b) for a, b in zip(x, y)]
                     for x, y in zip(self.sent, other.sent)]


def main():
    a, b = Replica(0), Replica(1)
    assert a.spend(6) and not a.spend(1)
    print('partition: A=0 B=4; A request for 1 is refused')
    assert b.transfer(3)
    assert (a.rights(), b.rights()) == (0, 1)
    print('transfer committed: A=0 B=1 in_transit=3')
    message = deepcopy(b)
    a.merge(message)
    a.merge(message)
    assert a.spend(1)
    b.merge(a)
    assert (a.rights(), b.rights()) == (2, 1)
    print('after duplicate delivery and sale: A=2 B=1 stock=3')
    old = Replica(0, (1, 0))
    clone = deepcopy(old)
    assert old.spend(1) and clone.spend(1)
    old.merge(clone)
    print(f'unsafe cloned owner: accepted=2 recorded={old.spent[0]} supply=1')


if __name__ == '__main__':
    main()
