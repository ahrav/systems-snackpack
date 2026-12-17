//! One-range ownership transfer with contiguous replay and retained retry results.
//!
//! Each method is an atomic model step. Production code must serialize writes
//! with the durable source fence and persist target data with its replay cursor.
//! Epochs 7 and 8 identify the source and target in this single-move model.
//!
//! ```
//! use resharding_cutover::Migration;
//! let mut m = Migration::default();
//! assert_eq!(m.source_write(7, 0, 5), 105);
//! m.snapshot();
//! m.source_write(7, 1, -2);
//! m.fence();
//! m.deliver(1);
//! m.activate();
//! assert_eq!(m.target_write(8, 1, -2), 103);
//! assert_eq!(m.view()[1], 103);
//! ```

use std::collections::BTreeMap;

/// An operation failed its authority, identity, or phase precondition.
pub const REJECTED: i64 = -9999;
/// A source record arrived before its predecessor.
pub const GAP: i64 = -8888;
/// A control operation completed, including an idempotent retry.
pub const PROGRESS: i64 = -7777;

#[derive(Clone, Debug)]
struct Record {
    id: u8,
    delta: i64,
    result: i64,
}

#[derive(Clone, Debug)]
struct Shard {
    balance: i64,
    receipts: BTreeMap<u8, (i64, i64)>,
}

impl Default for Shard {
    fn default() -> Self {
        Self {
            balance: 100,
            receipts: BTreeMap::new(),
        }
    }
}

impl Shard {
    fn write(&mut self, id: u8, delta: i64) -> (i64, bool) {
        if let Some(&(old_delta, result)) = self.receipts.get(&id) {
            return (if delta == old_delta { result } else { REJECTED }, false);
        }
        let Some(result) = self.balance.checked_add(delta) else {
            return (REJECTED, false);
        };
        self.balance = result;
        self.receipts.insert(id, (delta, result));
        (result, true)
    }
}

/// A single migration with an immutable snapshot and an ordered source log.
///
/// Control operations can be retried. Source fencing is irreversible here;
/// rollback and additional migrations require a separate ownership protocol.
#[derive(Clone, Debug, Default)]
pub struct Migration {
    source: Shard,
    log: Vec<Record>,
    target: Option<Shard>,
    applied: usize,
    fence: Option<usize>,
    active: bool,
}

impl Migration {
    /// Applies a source request while epoch 7 still owns the range.
    ///
    /// The authority check and mutation share one model step. A repeated ID
    /// returns its saved result only when the payload also matches.
    pub fn source_write(&mut self, epoch: u64, id: u8, delta: i64) -> i64 {
        if epoch != 7 || self.fence.is_some() {
            return REJECTED;
        }
        let (result, fresh) = self.source.write(id, delta);
        if fresh {
            self.log.push(Record { id, delta, result });
        }
        result
    }

    /// Installs the first consistent snapshot, including deduplication state.
    /// A retry preserves any target replay or client writes already committed.
    pub fn snapshot(&mut self) -> i64 {
        if self.target.is_none() {
            self.target = Some(self.source.clone());
            self.applied = self.log.len();
        }
        PROGRESS
    }

    /// Closes source admission and records the final committed log position.
    pub fn fence(&mut self) -> i64 {
        self.fence.get_or_insert(self.log.len());
        PROGRESS
    }

    /// Delivers a zero-based source-log record, rejecting gaps and late replay.
    /// Duplicate delivery before activation preserves the current target state.
    pub fn deliver(&mut self, index: usize) -> i64 {
        if self.active || self.target.is_none() || index >= self.log.len() {
            return REJECTED;
        }
        if index < self.applied {
            return PROGRESS;
        }
        if index != self.applied {
            return GAP;
        }
        let record = &self.log[index];
        let target = self.target.as_mut().expect("snapshot checked");
        let (result, fresh) = target.write(record.id, record.delta);
        assert!(fresh);
        assert_eq!(result, record.result);
        self.applied += 1;
        PROGRESS
    }

    /// Activates epoch 8 only after durable source fencing and complete replay.
    pub fn activate(&mut self) -> i64 {
        if self.target.is_none() || self.fence != Some(self.applied) {
            return REJECTED;
        }
        self.active = true;
        PROGRESS
    }

    /// Applies a target request at epoch 8 after activation.
    pub fn target_write(&mut self, epoch: u64, id: u8, delta: i64) -> i64 {
        if !self.active || epoch != 8 {
            return REJECTED;
        }
        self.target
            .as_mut()
            .expect("activated snapshot")
            .write(id, delta)
            .0
    }

    /// Reports source/target balances, source length, replay cursor, final
    /// fence, target activity, and source/target receipt counts, in that order.
    /// Missing target balance or fence is represented by -1.
    pub fn view(&self) -> [i64; 8] {
        [
            self.source.balance,
            self.target.as_ref().map_or(-1, |t| t.balance),
            self.log.len() as i64,
            self.applied as i64,
            self.fence.map_or(-1, |f| f as i64),
            i64::from(self.active),
            self.source.receipts.len() as i64,
            self.target.as_ref().map_or(0, |t| t.receipts.len() as i64),
        ]
    }

    /// Executes the fixed event alphabet used by the independent Python oracle.
    pub fn event(&mut self, event: u8) -> i64 {
        match event {
            0 => self.source_write(7, 0, 5),
            1 => self.source_write(7, 1, -2),
            2 => self.snapshot(),
            3 => self.fence(),
            4 => self.deliver(0),
            5 => self.deliver(1),
            6 => self.activate(),
            7 => self.target_write(8, 0, 5),
            8 => self.target_write(8, 2, 7),
            9 => self.source_write(7, 0, 6),
            10 => self.target_write(7, 2, 7),
            11 => self.source_write(8, 3, 9),
            _ => REJECTED,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_requires_fence_and_contiguous_replay() {
        let mut m = Migration::default();
        m.snapshot();
        m.source_write(7, 0, 5);
        m.source_write(7, 1, -2);
        assert_eq!(m.deliver(1), GAP);
        assert_eq!(m.activate(), REJECTED);
        m.fence();
        assert_eq!(m.activate(), REJECTED);
        m.deliver(0);
        assert_eq!(m.activate(), REJECTED);
        m.deliver(1);
        assert_eq!(m.activate(), PROGRESS);
        assert_eq!(m.view(), [103, 103, 2, 2, 2, 1, 2, 2]);
    }

    #[test]
    fn delayed_source_and_wrong_epoch_are_rejected() {
        let mut m = Migration::default();
        m.snapshot();
        m.fence();
        m.activate();
        assert_eq!(m.source_write(7, 0, 5), REJECTED);
        assert_eq!(m.source_write(8, 0, 5), REJECTED);
        assert_eq!(m.target_write(7, 0, 5), REJECTED);
        assert_eq!(m.target_write(8, 0, 5), 105);
    }

    #[test]
    fn lost_ack_preserves_original_result_across_move() {
        let mut m = Migration::default();
        m.source_write(7, 0, 5);
        m.snapshot();
        m.source_write(7, 1, -2);
        m.source_write(7, 2, 7);
        m.fence();
        m.deliver(1);
        m.deliver(2);
        m.activate();
        assert_eq!(m.target_write(8, 1, -2), 103);
        assert_eq!(m.target_write(8, 0, 5), 105);
        assert_eq!(m.target_write(8, 1, -3), REJECTED);
        assert_eq!(m.view()[1], 110);
    }

    #[test]
    fn controller_retries_cannot_replace_new_target_data() {
        let mut m = Migration::default();
        m.source_write(7, 0, 5);
        m.snapshot();
        m.fence();
        m.activate();
        m.target_write(8, 2, 7);
        let saved = m.view();
        m.snapshot();
        m.fence();
        m.activate();
        assert_eq!(m.deliver(0), REJECTED);
        assert_eq!(m.view(), saved);
    }

    #[test]
    fn repeated_delivery_and_overflow_preserve_state() {
        let mut m = Migration::default();
        m.snapshot();
        m.source_write(7, 0, 5);
        m.deliver(0);
        let saved = m.view();
        assert_eq!(m.deliver(0), PROGRESS);
        assert_eq!(m.source_write(7, 2, i64::MAX), REJECTED);
        assert_eq!(m.view(), saved);
    }
}
