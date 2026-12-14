//! One saved article on three devices. Run `cargo test -p topic138-observed-remove-set`.
//!
//! A complete snapshot accounts for every add up to each writer's counter.
//! Within that prefix, absence from the live set means removal.
//!
//! ```
//! use topic138_observed_remove_set::{Article, Device::*};
//! let mut first = Article::default();
//! first.save(A);
//! let mut b = first.clone();
//! b.remove();
//! assert!(b.merge(&first).live().is_empty());
//! let mut c = first;
//! c.save(C);
//! assert_eq!(b.merge(&c).live().iter().copied().collect::<Vec<_>>(), [(C, 1)]);
//! ```

use std::collections::BTreeSet;

/// Each device owns one durable counter and serializes its own saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Device {
    /// Original writer.
    A,
    /// Device that removes the article in the example.
    B,
    /// Offline device.
    C,
}

type Dot = (Device, u64);

/// Full state for one article within a fixed membership generation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Article {
    seen: [u64; 3],
    live: BTreeSet<Dot>,
}

impl Article {
    /// Create a unique dot. Call only on the writer's latest state.
    ///
    /// # Panics
    /// Panics at counter exhaustion. Retire the writer before reusing a dot.
    pub fn save(&mut self, writer: Device) {
        let n = &mut self.seen[writer as usize];
        *n = n.checked_add(1).expect("writer exhausted");
        self.live.insert((writer, *n));
    }

    /// Cancel all locally visible saves while preserving their causal context.
    pub fn remove(&mut self) {
        self.live.clear();
    }

    /// The article is saved if at least one dot survives.
    pub fn live(&self) -> &BTreeSet<(Device, u64)> {
        &self.live
    }

    /// Merge complete states from the same generation, in either order.
    pub fn merge(&self, other: &Self) -> Self {
        // Compare against the original prefixes. Joining them first loses new saves.
        let mut live = BTreeSet::new();
        for (source, peer) in [(self, other), (other, self)] {
            for &(writer, n) in &source.live {
                if n > peer.seen[writer as usize] || peer.live.contains(&(writer, n)) {
                    live.insert((writer, n));
                }
            }
        }
        Self {
            seen: std::array::from_fn(|i| self.seen[i].max(other.seen[i])),
            live,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Article, BTreeSet, Device::*, Dot};

    #[test]
    fn offline_save_survives_but_stale_snapshot_does_not() {
        let mut old = Article::default();
        old.save(A);
        let mut b = old.clone();
        b.remove();
        let mut c = old.clone();
        c.save(C);
        assert_eq!(b.merge(&old), b);
        let joined = b.merge(&c);
        assert_eq!(joined.live, BTreeSet::from([(C, 1)]));
        assert_eq!(joined.merge(&old).merge(&c), joined);
        assert_eq!(joined, c.merge(&b));

        // Even after C learns the removal, a queued copy can still carry A1.
        c = c.merge(&b);
        c.remove();
        assert_eq!(c.merge(&old), c);
        let lost = Article::default();
        assert_eq!(lost.merge(&old).live, BTreeSet::from([(A, 1)]));
    }

    #[test]
    #[should_panic(expected = "writer exhausted")]
    fn counters_never_wrap() {
        let mut state = Article::default();
        state.seen[0] = u64::MAX;
        state.save(A);
    }

    // The oracle stores all saves and explicit cancellations. A message unions
    // both logs. It never interprets an absent dot or consults a version vector.
    #[derive(Default, Clone)]
    struct Log {
        saves: BTreeSet<Dot>,
        removed: BTreeSet<Dot>,
    }

    impl Log {
        fn receive(&mut self, from: &Self) {
            self.saves.extend(&from.saves);
            self.removed.extend(&from.removed);
        }

        fn check(&self, actual: &Article) {
            let expected: BTreeSet<_> = self.saves.difference(&self.removed).copied().collect();
            assert_eq!(actual.live, expected);
            let mut counts = [0; 3];
            for &(writer, _) in &self.saves {
                counts[writer as usize] += 1;
            }
            assert_eq!(actual.seen, counts);
        }
    }

    #[test]
    fn every_five_step_history_then_delayed_replay() {
        // Each step chooses a destination, then save, remove, or receive from
        // either peer. Keep the snapshot after step one for delayed delivery.
        let mut checks = 0;
        for mut code in 0..12_u32.pow(5) {
            let mut states: [Article; 3] = std::array::from_fn(|_| Article::default());
            let mut logs: [Log; 3] = std::array::from_fn(|_| Log::default());
            let mut serial = [0; 3];
            let mut delayed = None;
            for step in 0..5 {
                let dest = code as usize % 3;
                let op = code as usize / 3 % 4;
                code /= 12;
                match op {
                    0 => {
                        let writer = [A, B, C][dest];
                        states[dest].save(writer);
                        serial[dest] += 1;
                        logs[dest].saves.insert((writer, serial[dest]));
                    }
                    1 => {
                        states[dest].remove();
                        logs[dest].removed = logs[dest].saves.clone();
                    }
                    _ => {
                        let src = (dest + op - 1) % 3;
                        states[dest] = states[dest].merge(&states[src]);
                        let sent = logs[src].clone();
                        logs[dest].receive(&sent);
                    }
                }
                logs[dest].check(&states[dest]);
                checks += 1;
                if step == 0 {
                    delayed = Some((states[dest].clone(), logs[dest].clone()));
                }
            }
            let (message, sent) = delayed.unwrap();
            for (state, mut log) in states.iter().zip(logs) {
                log.receive(&sent);
                let once = state.merge(&message);
                log.check(&once);
                assert_eq!(once.merge(&message), once);
                checks += 1;
            }
        }
        assert_eq!(checks, 1_990_656);
        println!("248832 histories, {checks} oracle comparisons");
    }
}
