//! A single checkpoint across two FIFO inputs. Run `cargo test -p topic137-checkpoint-alignment`.
//!
//! Frozen history plus channel state must contain each pre-barrier record once.
//! The trace keeps IDs for auditing. A real sum operator can store just its total.
//!
//! ```
//! use topic137_checkpoint_alignment::{snapshot, Mode, Event::*};
//! let input = [Data(0, 10), Barrier(0), Data(0, 7), Data(1, 3), Data(1, 5), Barrier(1)];
//! let aligned = snapshot(Mode::Aligned, &input).unwrap();
//! let early = snapshot(Mode::Unaligned, &input).unwrap();
//! assert_eq!((aligned.total(), aligned.held), (18, 1));
//! assert_eq!((early.total(), early.held), (10, 0));
//! assert_eq!(early.next, [1, 2]);
//! assert_eq!(early.recover(&[&[10, 7], &[3, 5, 2]]), Some(27));
//! ```

/// Strategy for deciding when to freeze the operator.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Drain to both markers and pause each input at its marker.
    Aligned,
    /// Freeze at the first marker and capture pending records on the other input.
    Unaligned,
}

/// One arrival for the same checkpoint ID, on input 0 or 1.
#[derive(Clone, Copy)]
pub enum Event {
    /// An input index and points to add.
    Data(usize, u32),
    /// The first source record after this marker belongs to replay.
    Barrier(usize),
}

/// A source position and value. Equal values can have different identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    /// Index of the input.
    pub input: usize,
    /// Zero-based index in this input's data log.
    pub offset: usize,
    /// Points to add.
    pub points: u32,
}

/// Local contribution to a checkpoint. The coordinator still has to complete it.
#[derive(Debug)]
pub struct Snapshot {
    /// First offset to read from each source on restart.
    pub next: [usize; 2],
    /// Records represented by the frozen total.
    pub frozen: Vec<Record>,
    /// Pending pre-barrier records saved for recovery.
    pub channel: Vec<Record>,
    /// Fast arrivals deferred during alignment. These remain in source replay.
    pub held: usize,
}

impl Snapshot {
    /// Operator total before draining saved channel data.
    pub fn total(&self) -> u128 {
        self.frozen.iter().map(|r| u128::from(r.points)).sum()
    }

    /// Restore against the same immutable logs. Reject a truncated prefix.
    pub fn recover(&self, logs: &[&[u32]; 2]) -> Option<u128> {
        let mut sum = self.total();
        for r in &self.channel {
            sum += u128::from(r.points);
        }
        for (log, start) in logs.iter().zip(self.next) {
            for &value in log.get(start..)? {
                sum += u128::from(value);
            }
        }
        Some(sum)
    }
}

/// Take the first complete local snapshot. Each log starts at zero.
/// Return `None` for missing, repeated or invalid markers before completion,
/// or an invalid data channel. This models ordered markers without overtaking.
pub fn snapshot(mode: Mode, arrivals: &[Event]) -> Option<Snapshot> {
    let mut saved = Snapshot {
        next: [0; 2],
        frozen: Vec::new(),
        channel: Vec::new(),
        held: 0,
    };
    let mut seen = [false; 2];
    for &event in arrivals {
        match event {
            Event::Barrier(i) => {
                if std::mem::replace(seen.get_mut(i)?, true) {
                    return None;
                }
                if seen == [true, true] {
                    return Some(saved);
                }
            }
            Event::Data(input, points) => {
                if *seen.get(input)? {
                    saved.held += usize::from(mode == Mode::Aligned);
                    continue;
                }
                let record = Record {
                    input,
                    offset: saved.next[input],
                    points,
                };
                saved.next[input] += 1;
                if mode == Mode::Unaligned && seen.contains(&true) {
                    saved.channel.push(record);
                } else {
                    saved.frozen.push(record);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Event::*, *};

    #[test]
    fn every_fifo_merge_and_cut() {
        // The oracle slices the original logs at independently chosen source
        // positions. It never uses the operator's counts to classify a record.
        let logs: [&[u32]; 2] = [&[4, 6, 0, 6], &[6, 8, u32::MAX, 4]];
        let mut checked = 0;
        for a in 0..=4 {
            for b in 0..=4 {
                let cut = [a, b];
                for mask in (0u16..1024).filter(|m| m.count_ones() == 5) {
                    let mut cursor = [0; 2];
                    let mut trace = Vec::new();
                    for bit in 0..10 {
                        let i = usize::from((mask >> bit) & 1);
                        let j = cursor[i];
                        trace.push(match j.cmp(&cut[i]) {
                            std::cmp::Ordering::Less => Data(i, logs[i][j]),
                            std::cmp::Ordering::Equal => Barrier(i),
                            std::cmp::Ordering::Greater => Data(i, logs[i][j - 1]),
                        });
                        cursor[i] += 1;
                    }
                    let first = trace.iter().position(|e| matches!(e, Barrier(_))).unwrap();
                    let last = trace.iter().rposition(|e| matches!(e, Barrier(_))).unwrap();
                    let Barrier(fast) = trace[first] else {
                        unreachable!()
                    };
                    let held = trace[first + 1..last]
                        .iter()
                        .filter(|e| matches!(e, Data(i, _) if *i == fast))
                        .count();
                    for mode in [Mode::Aligned, Mode::Unaligned] {
                        assert!(snapshot(mode, &trace[..last]).is_none());
                        let s = snapshot(mode, &trace).unwrap();
                        assert_eq!(s.next, cut);
                        assert_eq!(s.held, if mode == Mode::Aligned { held } else { 0 });
                        assert_eq!(
                            s.frozen.len(),
                            if mode == Mode::Aligned { a + b } else { first }
                        );
                        for (i, log) in logs.iter().enumerate() {
                            let audit: Vec<_> = s
                                .frozen
                                .iter()
                                .chain(&s.channel)
                                .filter(|r| r.input == i)
                                .map(|r| (r.offset, r.points))
                                .collect();
                            let prefix: Vec<_> =
                                log[..cut[i]].iter().copied().enumerate().collect();
                            assert_eq!(audit, prefix);
                        }
                        let total: u128 = logs
                            .iter()
                            .flat_map(|log| log.iter())
                            .map(|&v| u128::from(v))
                            .sum();
                        assert_eq!(s.recover(&logs), Some(total));
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, 12_600);
        println!("{checked} snapshots and incomplete prefixes checked");
    }

    #[test]
    fn rejects_bad_input_and_short_log() {
        for mode in [Mode::Aligned, Mode::Unaligned] {
            assert!(snapshot(mode, &[Barrier(0), Barrier(0), Barrier(1)]).is_none());
            assert!(snapshot(mode, &[Data(2, 1), Barrier(0), Barrier(1)]).is_none());
            assert!(snapshot(mode, &[Barrier(2), Barrier(1)]).is_none());
            let s = snapshot(mode, &[Barrier(1), Data(0, 0), Barrier(0)]).unwrap();
            assert_eq!(s.recover(&[&[], &[]]), None);
        }
    }
}
