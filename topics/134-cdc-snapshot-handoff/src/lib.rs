//! Replay complete commits after copying a consistent inventory snapshot.
//! The caller supplies one source generation and its ordered, gap-free log.
//! Positions are transaction ends. They can be sparse.
//!
//! ```
//! use topic134_cdc_snapshot_handoff::{Replica, Transaction};
//! let mut replica = Replica::from_snapshot([('A', 10), ('B', 7)], 40);
//! let tx = Transaction { end: 80, changes: vec![('A', Some(11)), ('B', None), ('C', Some(4))] };
//! assert!(replica.apply(&tx));
//! assert!(!replica.apply(&tx));
//! assert_eq!(replica.stock().get(&'C'), Some(&4));
//! ```

use std::collections::BTreeMap;

/// One committed source transaction in delivery order.
pub struct Transaction {
    /// Exclusive end position in a single source history.
    pub end: u64,
    /// Ordered after-images. A missing quantity deletes the key.
    pub changes: Vec<(char, Option<u32>)>,
}

/// An in-memory model of a destination with atomic transaction visibility.
/// The PostgreSQL and SQLite example exercises the durable boundary.
pub struct Replica {
    stock: BTreeMap<char, u32>,
    position: u64,
}

impl Replica {
    /// Install a complete source image together with its paired position.
    pub fn from_snapshot(rows: impl IntoIterator<Item = (char, u32)>, position: u64) -> Self {
        Self {
            stock: rows.into_iter().collect(),
            position,
        }
    }

    /// Borrow the installed inventory.
    pub fn stock(&self) -> &BTreeMap<char, u32> {
        &self.stock
    }

    /// Apply a whole commit with exclusive access. Return true on first delivery.
    pub fn apply(&mut self, tx: &Transaction) -> bool {
        if tx.end <= self.position {
            return false;
        }
        for &(key, quantity) in &tx.changes {
            if let Some(value) = quantity {
                self.stock.insert(key, value);
            } else {
                self.stock.remove(&key);
            }
        }
        self.position = tx.end;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Independent per-key oracle over the source history. The most recent
    // assignment or deletion decides visibility, including within one commit.
    fn image(history: &[Transaction]) -> BTreeMap<char, u32> {
        [('A', Some(10)), ('B', Some(7)), ('C', None)]
            .into_iter()
            .filter_map(|(key, initial)| {
                let quantity = history
                    .iter()
                    .rev()
                    .flat_map(|tx| tx.changes.iter().rev())
                    .find(|(changed, _)| *changed == key)
                    .map_or(initial, |(_, value)| *value);
                quantity.map(|q| (key, q))
            })
            .collect()
    }

    #[test]
    fn every_cut_and_replayed_prefix() {
        let variants = [
            vec![('A', Some(11)), ('B', None), ('C', Some(4))],
            vec![('B', Some(2)), ('B', None)],
            vec![('A', None), ('A', Some(5))],
            vec![('C', None)],
        ];
        let mut schedules = 0;
        for mut encoding in 0..4_usize.pow(4) {
            let mut history = Vec::new();
            for end in [80, 91, 200, 205] {
                history.push(Transaction {
                    end,
                    changes: variants[encoding % 4].clone(),
                });
                encoding /= 4;
            }
            for cut in 0..=history.len() {
                let position = history[..cut].last().map_or(40, |tx| tx.end);
                for restart in cut..=history.len() {
                    let mut replica = Replica::from_snapshot(image(&history[..cut]), position);
                    for (index, tx) in history[cut..restart].iter().enumerate() {
                        assert!(replica.apply(tx));
                        assert_eq!(replica.stock(), &image(&history[..cut + index + 1]));
                    }
                    // A lost acknowledgement can redeliver the entire tail.
                    for (i, tx) in history.iter().enumerate().skip(cut) {
                        assert_eq!(replica.apply(tx), i >= restart);
                        assert_eq!(replica.stock(), &image(&history[..restart.max(i + 1)]));
                    }
                    assert_eq!(replica.stock(), &image(&history));
                    schedules += 1;
                }
            }
        }
        assert_eq!(schedules, 3840);
    }
}
