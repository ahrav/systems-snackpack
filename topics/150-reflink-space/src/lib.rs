//! Model one dense file and immutable snapshots. Every distinct allocation
//! costs one unit while at least one file holds it. Run `cargo run -p
//! reflink-space --example budget` from the workspace root.
//!
//! ```
//! use reflink_space::Store;
//! let mut s = Store::new(*b"ABCD", 6);
//! s.snapshot();
//! assert!(s.unshare(1..3));
//! assert_eq!(s.used(), 6);
//! s.snapshot();
//! assert!(!s.write(1, b'x'));
//! ```

use std::{collections::HashSet, ops::Range, rc::Rc};

/// Each byte represents a full block's contents. Private blocks can be
/// overwritten in place. Metadata, sparse ranges and delayed errors are excluded.
#[derive(Debug)]
pub struct Store<const N: usize> {
    live: [Rc<u8>; N],
    saved: Vec<[Rc<u8>; N]>,
    capacity: usize,
}

impl<const N: usize> Store<N> {
    /// Start with one separate allocation per position. Requires capacity >= N.
    pub fn new(bytes: [u8; N], capacity: usize) -> Self {
        assert!(capacity >= N);
        Self {
            live: bytes.map(Rc::new),
            saved: vec![],
            capacity,
        }
    }

    /// Save the current file. The model charges only data blocks.
    pub fn snapshot(&mut self) {
        self.saved.push(self.live.clone());
    }

    /// Remove a snapshot by its current zero-based index. Later indices shift down.
    pub fn expire(&mut self, index: usize) {
        self.saved.remove(index);
    }

    /// Count distinct allocations. Equal contents can occupy separate blocks.
    pub fn used(&self) -> usize {
        self.live
            .iter()
            .chain(self.saved.iter().flatten())
            .map(Rc::as_ptr)
            .collect::<HashSet<_>>()
            .len()
    }

    /// Read the current contents of the live file.
    pub fn live(&self) -> [u8; N] {
        self.live.each_ref().map(|b| **b)
    }

    /// Read a retained snapshot by its current zero-based index.
    pub fn saved(&self, index: usize) -> [u8; N] {
        self.saved[index].each_ref().map(|b| **b)
    }

    /// Count additional blocks required for an in-bounds range at this instant.
    pub fn needed(&self, range: Range<usize>) -> usize {
        self.live[range]
            .iter()
            .filter(|block| Rc::strong_count(block) > 1)
            .count()
    }

    /// Privatize an in-bounds range without changing bytes. Refusal leaves
    /// the model unchanged. A later snapshot can share the range again.
    pub fn unshare(&mut self, range: Range<usize>) -> bool {
        if self.needed(range.clone()) > self.capacity - self.used() {
            return false;
        }
        for block in &mut self.live[range] {
            Rc::make_mut(block);
        }
        true
    }

    /// Overwrite one valid position, or return false if its copy cannot fit.
    pub fn write(&mut self, pos: usize, value: u8) -> bool {
        if !self.unshare(pos..pos + 1) {
            return false;
        }
        *Rc::make_mut(&mut self.live[pos]) = value;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expire_releases_only_the_last_reference() {
        let mut s = Store::new(*b"ABCD", 6);
        s.snapshot();
        assert!(s.write(1, b'x'));
        assert!(s.write(1, b'X'));
        assert_eq!(s.used(), 5);
        s.snapshot();
        assert_eq!(s.needed(1..3), 2);
        assert!(!s.unshare(1..3));
        assert_eq!(s.used(), 5);
        assert!(s.write(1, b'Y'));
        assert!(!s.write(2, b'Z'));
        assert_eq!(s.saved(0), *b"ABCD");
        s.expire(0);
        assert_eq!(s.used(), 5);
        assert!(s.write(2, b'Z'));
        assert_eq!(s.saved(0), *b"AXCD");
        assert_eq!(s.live(), *b"AYZD");
    }

    #[test]
    fn same_bytes_can_require_three_distinct_allocations() {
        let mut s = Store::new([9, 9], 3);
        s.snapshot();
        assert!(s.unshare(1..2));
        assert!(s.write(1, 9));
        assert_eq!(s.used(), 3);
        assert!(s.unshare(2..2));
        s.snapshot();
        assert!(!s.write(1, 9));
        s.expire(0);
        assert_eq!(s.used(), 2);
        assert!(s.write(1, 9));
    }

    // The oracle saves full byte arrays. For each position it counts changes
    // in allocation generation along the ordered history, including the live file.
    #[test]
    fn compare_with_version_history() {
        for capacity in 2..=5 {
            for mut trace in 0..6usize.pow(6) {
                let mut s = Store::new([0, 0], capacity);
                let mut bytes = [0, 0];
                let mut born = [0, 0];
                let mut history: Vec<([u8; 2], [u8; 2])> = Vec::new();
                let cost = |history: &[([u8; 2], [u8; 2])], mut newer: [u8; 2]| {
                    let mut blocks = 2;
                    for &(_, older) in history.iter().rev() {
                        blocks +=
                            usize::from(older[0] != newer[0]) + usize::from(older[1] != newer[1]);
                        newer = older;
                    }
                    blocks
                };
                for step in 1..=6 {
                    let op = trace % 6;
                    trace /= 6;
                    match op {
                        0 => {
                            s.snapshot();
                            history.push((bytes, born));
                        }
                        1 | 2 if !history.is_empty() => {
                            let i = if op == 1 { 0 } else { history.len() - 1 };
                            history.remove(i);
                            s.expire(i);
                        }
                        1 | 2 => (),
                        _ => {
                            let mut next = born;
                            if op == 5 {
                                next.fill(step);
                            } else {
                                next[op - 3] = step;
                            }
                            let fits = cost(&history, next) <= capacity;
                            if op == 5 {
                                assert_eq!(s.unshare(0..2), fits);
                            } else {
                                assert_eq!(s.write(op - 3, step), fits);
                                if fits {
                                    bytes[op - 3] = step;
                                }
                            }
                            if fits {
                                born = next;
                            }
                        }
                    }
                    assert_eq!(s.live(), bytes);
                    assert_eq!(s.used(), cost(&history, born));
                    for (i, (expected, _)) in history.iter().enumerate() {
                        assert_eq!(s.saved(i), *expected);
                    }
                }
            }
        }
    }
}
