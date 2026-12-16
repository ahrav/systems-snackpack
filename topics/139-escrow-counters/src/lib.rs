//! Fixed-supply escrow with two durable, serialized owners.
//!
//! Each owner advances only its spend and outgoing-transfer counters. Full
//! snapshots merge by componentwise maximum. Missing incoming transfers reduce
//! availability. Owners must retain their latest counters across recovery and
//! persist mutations before acknowledging sales or publishing transfers.
//!
//! This in-memory model assumes trusted snapshots of the same inventory and
//! one live writer per owner. It supplies neither persistence nor fencing.
//!
//! ```
//! use topic139_escrow_counters::{Owner, Replica};
//! let mut a = Replica::new(Owner::A, [6, 4]);
//! let mut b = Replica::new(Owner::B, [6, 4]);
//! assert!(a.spend(6).unwrap());
//! assert!(!a.spend(1).unwrap());
//! assert!(b.transfer(3).unwrap());
//! a.merge(&b.snapshot()).unwrap();
//! assert_eq!(a.rights(), 3);
//! ```

/// A stable writer identity within this two-owner inventory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Owner {
    /// First owner.
    A,
    /// Second owner.
    B,
}

impl Owner {
    fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
        }
    }
}

/// A trusted full snapshot; copying it grants no writer authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    initial: [u64; 2],
    sent: [u64; 2],
    spent: [u64; 2],
}

impl Snapshot {
    /// Remaining stock in this snapshot, possibly stale relative to remote sales.
    pub fn stock(&self) -> u128 {
        self.initial.iter().map(|&v| u128::from(v)).sum::<u128>()
            - self.spent.iter().map(|&v| u128::from(v)).sum::<u128>()
    }

    /// Joins trusted snapshots from one inventory's compatible writer histories.
    ///
    /// Equal initial allocations are checked. Inventory identity, authentication,
    /// and exclusive writer authority are preconditions enforced by the caller.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if self.initial != other.initial {
            return Err(Error::DifferentAllocation);
        }
        for i in 0..2 {
            self.sent[i] = self.sent[i].max(other.sent[i]);
            self.spent[i] = self.spent[i].max(other.spent[i]);
        }
        Ok(())
    }
}

/// A rejected mutation or incompatible snapshot. Errors preserve the old state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// A cumulative counter would exceed its representation.
    CounterExhausted,
    /// The snapshot has a different fixed initial allocation.
    DifferentAllocation,
}

/// One owner with its latest local state and possibly delayed remote state.
#[derive(Debug)]
pub struct Replica {
    owner: Owner,
    state: Snapshot,
}

impl Replica {
    /// Creates one owner for a fresh inventory with a shared fixed allocation.
    ///
    /// Call once per owner and inventory. Recovery must restore committed state.
    /// Creating another active writer with this identity violates the contract.
    pub fn new(owner: Owner, initial: [u64; 2]) -> Self {
        Self {
            owner,
            state: Snapshot {
                initial,
                sent: [0; 2],
                spent: [0; 2],
            },
        }
    }

    /// Returns rights this owner can spend using its current durable history.
    pub fn rights(&self) -> u128 {
        let i = self.owner.index();
        u128::from(self.state.initial[i]) + u128::from(self.state.sent[1 - i])
            - u128::from(self.state.sent[i])
            - u128::from(self.state.spent[i])
    }

    /// Consumes rights atomically in this model; false means local exhaustion.
    pub fn spend(&mut self, amount: u64) -> Result<bool, Error> {
        if self.rights() < u128::from(amount) {
            return Ok(false);
        }
        let slot = &mut self.state.spent[self.owner.index()];
        *slot = slot.checked_add(amount).ok_or(Error::CounterExhausted)?;
        Ok(true)
    }

    /// Removes local rights for the other owner, who gains them after merge.
    pub fn transfer(&mut self, amount: u64) -> Result<bool, Error> {
        if self.rights() < u128::from(amount) {
            return Ok(false);
        }
        let slot = &mut self.state.sent[self.owner.index()];
        *slot = slot.checked_add(amount).ok_or(Error::CounterExhausted)?;
        Ok(true)
    }

    /// Returns the complete state for delayed, repeated, or reordered delivery.
    pub fn snapshot(&self) -> Snapshot {
        self.state.clone()
    }

    /// Learns a snapshot without rolling back this owner's current counters.
    pub fn merge(&mut self, snapshot: &Snapshot) -> Result<(), Error> {
        self.state.merge(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skew_strands_rights_until_transfer_arrives() {
        let mut a = Replica::new(Owner::A, [6, 4]);
        let mut b = Replica::new(Owner::B, [6, 4]);
        let mut accepted = 0;
        for _ in 0..8 {
            accepted += u64::from(a.spend(1).unwrap());
        }
        for _ in 0..2 {
            accepted += u64::from(b.spend(1).unwrap());
        }
        assert_eq!(accepted, 8);
        assert_eq!((a.rights(), b.rights()), (0, 2));
        b.transfer(2).unwrap();
        a.merge(&b.snapshot()).unwrap();
        assert!(a.spend(2).unwrap());
        assert_eq!(a.snapshot().stock(), 0);
    }

    #[test]
    fn transfer_is_unavailable_until_delivered_and_replay_is_idempotent() {
        let mut a = Replica::new(Owner::A, [2, 0]);
        let mut b = Replica::new(Owner::B, [2, 0]);
        assert!(a.transfer(2).unwrap());
        assert_eq!((a.rights(), b.rights()), (0, 0));
        let message = a.snapshot();
        b.merge(&message).unwrap();
        assert!(b.spend(2).unwrap());
        b.merge(&message).unwrap();
        assert!(!b.spend(1).unwrap());
        assert_eq!(b.snapshot().stock(), 0);
    }

    #[test]
    fn same_owner_fork_hides_an_acknowledged_sale() {
        let mut a = Replica::new(Owner::A, [1, 0]);
        let mut fork = Replica::new(Owner::A, [1, 0]);
        assert!(a.spend(1).unwrap());
        assert!(fork.spend(1).unwrap());
        a.merge(&fork.snapshot()).unwrap();
        assert_eq!(a.state.spent[0], 1);
    }

    #[test]
    fn compatible_snapshot_merge_has_join_laws() {
        let mut a = Replica::new(Owner::A, [2, 1]);
        let mut b = Replica::new(Owner::B, [2, 1]);
        let x = a.snapshot();
        a.transfer(1).unwrap();
        let y = a.snapshot();
        b.merge(&y).unwrap();
        b.spend(2).unwrap();
        let z = b.snapshot();
        let mut left = x.clone();
        left.merge(&y).unwrap();
        left.merge(&z).unwrap();
        let mut yz = y.clone();
        yz.merge(&z).unwrap();
        let mut right = x.clone();
        right.merge(&yz).unwrap();
        assert_eq!(left, right);
        let mut reverse = z.clone();
        reverse.merge(&y).unwrap();
        reverse.merge(&x).unwrap();
        assert_eq!(left, reverse);
        left.merge(&left.clone()).unwrap();
        assert_eq!(left, right);
    }

    #[test]
    fn overflow_and_wrong_allocation_preserve_state() {
        let mut a = Replica::new(Owner::A, [u64::MAX, 1]);
        let mut b = Replica::new(Owner::B, [u64::MAX, 1]);
        a.spend(u64::MAX).unwrap();
        b.transfer(1).unwrap();
        a.merge(&b.snapshot()).unwrap();
        let before = a.snapshot();
        assert_eq!(a.spend(1), Err(Error::CounterExhausted));
        assert_eq!(a.snapshot(), before);
        let wrong = Replica::new(Owner::B, [1, 1]).snapshot();
        assert_eq!(a.merge(&wrong), Err(Error::DifferentAllocation));
        assert_eq!(a.snapshot(), before);

        let mut a = Replica::new(Owner::A, [u64::MAX, 0]);
        let mut b = Replica::new(Owner::B, [u64::MAX, 0]);
        a.transfer(u64::MAX).unwrap();
        b.merge(&a.snapshot()).unwrap();
        b.transfer(1).unwrap();
        a.merge(&b.snapshot()).unwrap();
        let before = a.snapshot();
        assert_eq!(a.transfer(1), Err(Error::CounterExhausted));
        assert_eq!(a.snapshot(), before);
    }
}
