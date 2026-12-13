//! Model one logical rewards subscriber. Each call represents an atomic commit.
//! Run `cargo test -p topic136-transactional-outbox`. The Python tests exercise
//! the corresponding storage and publication boundaries.
//!
//! ```
//! use topic136_transactional_outbox::Account;
//! let mut account = Account::default();
//! assert_eq!(account.credit(42, 7), Ok(true));
//! assert_eq!(account.credit(42, 7), Ok(false));
//! assert_eq!(account.total(), 7);
//! ```

use std::collections::BTreeMap;

/// A single subscriber's balance and permanent event receipts.
#[derive(Debug, Default, PartialEq, Eq, Clone)]
pub struct Account {
    receipts: BTreeMap<u64, u64>,
    total: u64,
}

/// Reasons to abort without changing the account.
#[derive(Debug, PartialEq, Eq)]
pub enum Abort {
    /// The producer reused an ID with a different amount.
    Mismatch,
    /// The resulting balance would exceed the representation.
    Overflow,
}

impl Account {
    /// Return true for a new grant, false for an identical replay.
    /// A failed credit leaves both the receipt and balance unchanged.
    pub fn credit(&mut self, event: u64, points: u64) -> Result<bool, Abort> {
        if let Some(&prior) = self.receipts.get(&event) {
            return if prior == points {
                Ok(false)
            } else {
                Err(Abort::Mismatch)
            };
        }
        let next = self.total.checked_add(points).ok_or(Abort::Overflow)?;
        self.receipts.insert(event, points);
        self.total = next;
        Ok(true)
    }

    /// Sum of distinct grants applied so far.
    pub fn total(&self) -> u64 {
        self.total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_delivery_histories() {
        // Two equal grants must remain distinct. Reusing either ID with a
        // different amount must fail, even after intervening deliveries.
        let messages = [(42, 7), (43, 7), (42, 9), (43, 9)];
        for mut code in 0..4_u32.pow(6) {
            let mut account = Account::default();
            let mut log = Vec::new();
            for _ in 0..6 {
                let (id, amount) = messages[(code % 4) as usize];
                code /= 4;
                // The oracle searches raw deliveries, including rejected ones.
                // With these small values the first observation always fits.
                let first = |key| log.iter().find(|&&(k, _)| k == key).map(|&(_, p)| p);
                let expected = match first(id) {
                    None => Ok(true),
                    Some(p) if p == amount => Ok(false),
                    Some(_) => Err(Abort::Mismatch),
                };
                assert_eq!(account.credit(id, amount), expected);
                log.push((id, amount));
                let total: u64 = [42, 43]
                    .into_iter()
                    .filter_map(|k| log.iter().find(|&&(x, _)| x == k))
                    .map(|&(_, p)| p)
                    .sum();
                assert_eq!(account.total(), total);
            }
        }
    }

    #[test]
    fn failed_credit_leaves_no_receipt() {
        let mut account = Account::default();
        assert_eq!(account.credit(0, u64::MAX), Ok(true));
        let before = account.clone();
        assert_eq!(account.credit(1, 1), Err(Abort::Overflow));
        assert_eq!(account, before);
        assert_eq!(account.credit(0, u64::MAX), Ok(false));
    }
}
