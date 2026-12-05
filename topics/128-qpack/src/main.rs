//! Predict which sections wait for one insert. Run with
//! `cargo run -p topic128-qpack` to emit the oracle comparison table.
//! Each bit denotes a different request. The encoder prepares four requests
//! before feedback and references the entry whenever the limit allows.

fn waiting(limit: u8, before: u8) -> u8 {
    assert!(limit <= 4 && before < 16);
    let referenced = (1 << limit) - 1;
    referenced & before
}

fn main() {
    for limit in 0..=4 {
        for before in 0..16 {
            println!("{limit} {before} {}", waiting(limit, before));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_and_delivery_are_separate() {
        assert_eq!(waiting(2, 0b1010), 0b0010);
        assert_eq!(waiting(4, 0), 0);
    }

    #[test]
    fn limits_bound_the_burst() {
        assert_eq!(waiting(0, 15), 0);
        assert_eq!(waiting(4, 15), 15);
    }
}
