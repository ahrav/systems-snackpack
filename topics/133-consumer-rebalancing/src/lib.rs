//! Compute a safe Kafka restart position for one partition assignment.
//!
//! The poll thread registers every delivered record in order before dispatch.
//! A worker reports completion only after its effect is durable. Give each
//! assignment a distinct local grant and create a fresh tracker on reassignment.
//! The sink must enforce its own write authority.
//!
//! ```
//! use topic133_consumer_rebalancing::Progress;
//! let mut p = Progress::new(7, 40);
//! p.deliver(40);
//! p.deliver(43);
//! assert!(p.complete(7, 43));
//! assert_eq!(p.restart_at(), 40);
//! assert!(p.complete(7, 40));
//! assert_eq!(p.restart_at(), 44);
//! ```
use std::collections::BTreeSet;

/// Outstanding offsets for one partition and one assignment.
pub struct Progress {
    grant: u64,
    fetched_to: u64,
    outstanding: BTreeSet<u64>,
}

impl Progress {
    /// Begin tracking at the position selected for this assignment.
    pub fn new(grant: u64, position: u64) -> Self {
        Self {
            grant,
            fetched_to: position,
            outstanding: BTreeSet::new(),
        }
    }

    /// Register the next visible record. Kafka offsets fit in a signed 64-bit integer.
    ///
    /// # Panics
    /// Panics for a repeated, backward or out-of-range offset. A seek starts a fresh tracker.
    pub fn deliver(&mut self, offset: u64) {
        assert!(offset >= self.fetched_to && offset < i64::MAX as u64);
        self.outstanding.insert(offset);
        self.fetched_to = offset + 1;
    }

    /// Accept a durable completion once, while the originating grant is current.
    pub fn complete(&mut self, grant: u64, offset: u64) -> bool {
        grant == self.grant && self.outstanding.remove(&offset)
    }

    /// Earliest outstanding record, or the position following the last delivery.
    pub fn restart_at(&self) -> u64 {
        self.outstanding.first().copied().unwrap_or(self.fetched_to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_callback_cannot_finish_the_new_delivery() {
        let mut b = Progress::new(8, 40);
        b.deliver(40);
        assert!(!b.complete(7, 40));
        assert!(!b.complete(8, 41));
        assert_eq!(b.restart_at(), 40);
        assert!(b.complete(8, 40));
        assert!(!b.complete(8, 40));
        assert_eq!(b.restart_at(), 41);
    }

    #[test]
    fn compare_every_short_callback_history_with_a_delivery_list() {
        let records = [40, 43, 47];
        // Each callback picks a record and either the stale or the live grant.
        for mut history in 0..6_usize.pow(5) {
            let mut p = Progress::new(8, 40);
            for r in records {
                p.deliver(r);
            }
            let mut done = [false; 3];
            for _ in 0..5 {
                let call = history % 6;
                history /= 6;
                let i = call % 3;
                let current = call >= 3;
                let accepted = current && !done[i];
                assert_eq!(
                    p.complete(if current { 8 } else { 7 }, records[i]),
                    accepted
                );
                done[i] |= current;
                let expected = done.iter().position(|d| !d).map_or(48, |i| records[i]);
                assert_eq!(p.restart_at(), expected);
            }
        }
    }
}
