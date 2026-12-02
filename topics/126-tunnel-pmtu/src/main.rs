//! Find a confirmed payload size on a fixed, lossless IP-in-IP path.
//! Run with `cargo run -p topic126-tunnel-pmtu`. Sizes are UDP payload bytes.

/// Search a monotone delivery predicate after confirming the base size.
/// A failed base leaves the usable size unknown.
fn discover(base: u16, cap: u16, mut ack: impl FnMut(u16) -> bool) -> Option<u16> {
    if base > cap || !ack(base) {
        return None;
    }
    let (mut low, mut high) = (base, cap);
    while low < high {
        let probe = low + (high - low).div_ceil(2);
        if ack(probe) {
            low = probe;
        } else {
            high = probe - 1;
        }
    }
    Some(low)
}

fn fits(payload: u16, outer_mtu: u16) -> bool {
    u32::from(payload) + 8 + 20 + 20 <= u32::from(outer_mtu)
}

fn main() {
    for size in [64, 1452, 1453, 1472] {
        println!(
            "{size} {}",
            if fits(size, 1500) { "ACK" } else { "silence" }
        );
    }
    let confirmed = discover(1200, 1472, |size| fits(size, 1500)).unwrap();
    println!("largest confirmed UDP payload: {confirmed}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_agrees_with_exhaustive_deliveries() {
        for mtu in 1200..=1550 {
            let expected = (1200..=1472).rfind(|&n| fits(n, mtu));
            assert_eq!(discover(1200, 1472, |n| fits(n, mtu)), expected);
        }
    }

    #[test]
    fn boundaries() {
        assert!(fits(1452, 1500));
        assert!(!fits(1453, 1500));
        assert!(!fits(u16::MAX, u16::MAX));
        assert_eq!(discover(0, u16::MAX, |_| true), Some(u16::MAX));
        assert_eq!(discover(2, 1, |_| panic!()), None);
    }
}
