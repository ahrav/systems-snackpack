//! Conditional installation of a derived price after computing it outside a transaction.
//!
//! A caller must compare the token and install the result as one operation. The SQL
//! examples in the topic demonstrate the database equivalent.
//!
//! ```
//! use topic135_backfill_races::Price;
//! let mut price = Price { id: 42, incarnation: 1, revision: 7, unit: 1000, pair: None };
//! let saved = price.prepare();
//! price.revision += 1;
//! price.unit = 1200;
//! price.pair = Some(2400);
//! assert!(!saved.install(&mut price));
//! assert_eq!(price.pair, Some(2400));
//! ```

/// One product. Every change to the input advances its revision. A replacement
/// at the same ID receives a fresh incarnation. Neither token may wrap or repeat.
#[derive(Clone, Copy, Debug)]
pub struct Price {
    /// Immutable product key within this incarnation.
    pub id: u64,
    /// Distinguishes successive products at the same key.
    pub incarnation: u64,
    /// Source revision within the incarnation.
    pub revision: u64,
    /// Price of a single item, in cents.
    pub unit: u32,
    /// Materialized price of two items, or missing.
    pub pair: Option<u64>,
}

/// Saved work for one observed product version.
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    token: (u64, u64, u64),
    pair: u64,
}

impl Price {
    fn token(&self) -> (u64, u64, u64) {
        (self.id, self.incarnation, self.revision)
    }

    /// Compute using the inputs and identity of this snapshot.
    pub fn prepare(&self) -> Candidate {
        Candidate {
            token: self.token(),
            pair: u64::from(self.unit) * 2,
        }
    }
}

impl Candidate {
    /// Install while holding exclusive access. Returns false if the token changed.
    pub fn install(self, current: &mut Price) -> bool {
        if self.token != current.token() {
            return false;
        }
        current.pair = Some(self.pair);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn original() -> Price {
        Price {
            id: 42,
            incarnation: 1,
            revision: 7,
            unit: 1000,
            pair: None,
        }
    }

    #[test]
    fn key_identity_and_price_width() {
        let row = Price {
            unit: u32::MAX,
            ..original()
        };
        let mut other = Price { id: 43, ..row };
        assert!(!row.prepare().install(&mut other));
        assert_eq!(other.pair, None);
        assert!(other.prepare().install(&mut other));
        assert_eq!(other.pair, Some(8_589_934_590));
    }

    #[test]
    fn two_workers_against_foreground_history() {
        // Each actor has two ordered steps. Generate every interleaving.
        // Foreground writes can maintain the derived value, invalidate it, or
        // replace the product and reuse its initial revision under a new incarnation.
        fn visit(order: &mut Vec<usize>, counts: &mut [usize; 3], histories: &mut usize) {
            if order.len() < 6 {
                for actor in 0..3 {
                    if counts[actor] < 2 {
                        counts[actor] += 1;
                        order.push(actor);
                        visit(order, counts, histories);
                        order.pop();
                        counts[actor] -= 1;
                    }
                }
                return;
            }
            for first in 0..3 {
                for second in 0..3 {
                    let mut row = original();
                    let mut saved = [None, None];
                    let mut changes = 0;
                    let mut last_read_at = [0; 2];
                    for &actor in order.iter() {
                        if actor == 2 {
                            let kind = [first, second][changes];
                            changes += 1;
                            row.unit = [1000, 1200, 1000][changes];
                            if kind == 2 {
                                row.incarnation += 1;
                                row.revision = 7;
                            } else {
                                row.revision += 1;
                            }
                            row.pair = (kind == 0).then_some([2000, 2400, 2000][changes]);
                        } else if let Some(candidate) = saved[actor].take() {
                            // The oracle uses the number of foreground events since capture.
                            let applied = Candidate::install(candidate, &mut row);
                            assert_eq!(applied, last_read_at[actor] == changes);
                        } else {
                            saved[actor] = Some(row.prepare());
                            last_read_at[actor] = changes;
                        }
                        if let Some(actual) = row.pair {
                            assert_eq!(actual, [2000, 2400, 2000][changes]);
                        }
                    }
                    assert!(row.prepare().install(&mut row));
                    assert_eq!(row.pair, Some(2000));
                    *histories += 1;
                }
            }
        }
        let mut histories = 0;
        visit(&mut Vec::new(), &mut [0; 3], &mut histories);
        assert_eq!(histories, 810);
    }
}
