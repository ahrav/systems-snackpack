//! Compare conditional and weighted price lookups, and replay counter schedules.
//! Both scans sum the prices of selected rows. Use `price model` for the
//! synthetic trace, or `price gated mixed 32` for a checked, timed scan.

use std::hint::black_box;
use std::time::Instant;

const KEYS: usize = 1 << 16;
type Prices = [u32; KEYS];
type Row = (u16, bool);

#[inline(never)]
fn gated(rows: &[Row], prices: &Prices) -> u64 {
    let mut total = 0;
    for &(key, selected) in rows {
        if selected {
            total += u64::from(prices[key as usize]);
        }
    }
    total
}

#[inline(never)]
fn weighted(rows: &[Row], prices: &Prices) -> u64 {
    rows.iter()
        .map(|&(key, selected)| u64::from(prices[key as usize]) * u64::from(selected))
        .sum()
}

// Count occurrences by key first, then price each bucket exactly once.
fn invoice(rows: &[Row], prices: &Prices) -> u64 {
    let mut counts = vec![0_u64; KEYS];
    for &(key, selected) in rows {
        counts[key as usize] += u64::from(selected);
    }
    counts
        .iter()
        .zip(prices)
        .map(|(n, &p)| n * u64::from(p))
        .sum()
}

fn batch(pattern: &str) -> Vec<Row> {
    let mut state = 0x72ac_1309_u32;
    let mut draw = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    (0..10 * KEYS)
        .map(|i| {
            let key = draw() as u16;
            let flag = draw() >> 31 != 0;
            let sparse = i % 64 == 0;
            let selected = match pattern {
                "quiet" => sparse,
                "mixed" if i < 9 * KEYS => sparse,
                "mixed" | "busy" => flag,
                _ => panic!("use quiet, mixed or busy"),
            };
            (key, selected)
        })
        .collect()
}

// Each bit denotes one equal-duration interval in the synthetic trace.
fn estimate(mask: u16) -> Option<f64> {
    assert!(mask < 1024);
    let observed = if mask & (1 << 9) != 0 { 45.0 } else { 0.0 };
    let running = mask.count_ones();
    (running > 0).then(|| observed * 10.0 / f64::from(running))
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["model"] {
        for mask in [1023, 511, 1022, 0] {
            println!("{mask:010b} estimate={:?}", estimate(mask));
        }
        return;
    }
    let [method, pattern, passes] = args.as_slice() else {
        panic!("use model or <gated|weighted> <quiet|mixed|busy> <passes>");
    };
    let passes: u32 = passes.parse().unwrap();
    assert!(passes > 0);
    let scan = match method.as_str() {
        "gated" => gated,
        "weighted" => weighted,
        _ => panic!("use gated or weighted"),
    };
    let rows = batch(pattern);
    let prices: Box<Prices> = (1..=KEYS as u32)
        .collect::<Vec<_>>()
        .into_boxed_slice()
        .try_into()
        .unwrap();
    let expected = invoice(&rows, &prices);
    for _ in 0..3 {
        assert_eq!(scan(black_box(&rows), black_box(&prices)), expected);
    }
    let mut checks = vec![0; passes as usize];
    let start = Instant::now();
    for result in &mut checks {
        *result = black_box(scan(black_box(&rows), black_box(&prices)));
    }
    let ns = start.elapsed().as_nanos();
    assert!(checks.iter().all(|&v| v == expected));
    let selected = rows.iter().filter(|r| r.1).count();
    println!("{method},{pattern},{passes},{selected},{expected},{ns}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_every_schedule() {
        // Enumerate actual events in ten intervals independently of the estimator.
        let misses = [0_u32, 0, 0, 0, 0, 0, 0, 0, 0, 45];
        for mask in 0..1024 {
            let mut seen = 0;
            let mut duration = 0;
            for (i, count) in misses.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    seen += count;
                    duration += 1;
                }
            }
            let want = (duration > 0).then(|| f64::from(seen * 10) / f64::from(duration));
            assert_eq!(estimate(mask), want);
        }
    }

    #[test]
    fn all_short_selections() {
        let mut prices: Box<Prices> = vec![0; KEYS].into_boxed_slice().try_into().unwrap();
        prices[0] = u32::MAX;
        prices[KEYS - 1] = 19;
        let keys = [0, 1, 65535, 0, 0, 65535, 1, 1];
        for n in 0..=keys.len() {
            for bits in 0..1 << n {
                let rows: Vec<_> = (0..n).map(|i| (keys[i], bits & (1 << i) != 0)).collect();
                let expected: u64 = rows
                    .iter()
                    .filter(|r| r.1)
                    .map(|r| match r.0 {
                        0 => 4_294_967_295,
                        65535 => 19,
                        _ => 0,
                    })
                    .sum();
                assert_eq!(gated(&rows, &prices), expected);
                assert_eq!(weighted(&rows, &prices), expected);
            }
        }
    }

    #[test]
    fn full_inputs() {
        let prices: Box<Prices> = vec![17; KEYS].into_boxed_slice().try_into().unwrap();
        for pattern in ["quiet", "mixed", "busy"] {
            let rows = batch(pattern);
            let expected = 17 * rows.iter().filter(|r| r.1).count() as u64;
            assert_eq!(invoice(&rows, &prices), expected);
            assert_eq!(gated(&rows, &prices), expected);
            assert_eq!(weighted(&rows, &prices), expected);
        }
    }
}
