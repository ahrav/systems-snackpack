//! Time one method and one warm buffer per process. Run via measurements/scan.py.

use std::{env, hint::black_box, time::Instant};
use systems_snackpack_topic_001::{
    count_eq_scalar, count_eq_simd, count_eq_swar, count_eq_swar_prefilter,
};

fn main() {
    let mut args = env::args().skip(1);
    let scan = match args.next().as_deref() {
        Some("loop") => count_eq_scalar,
        Some("prefilter") => count_eq_swar_prefilter,
        Some("exact") => count_eq_swar,
        Some("simd") => count_eq_simd,
        _ => panic!("expected loop, prefilter, exact or simd"),
    };
    let (period, stride, size): (&[u8], usize, usize) = match args.next().as_deref() {
        Some("short") => (b"\n\x0bA\nB\x8a\x0bC", 8, 7),
        Some("tail") => (b"\n\x0bA\nB\x8a\x0bC", 8, 17),
        Some("sparse") => (b"\n", 256, 65539),
        Some("spaced") => (b"\n\x0bAAAAAA", 8, 65539),
        Some("cluster") => (b"\n\n\n\n\n\n\n\n", 64, 65539),
        _ => panic!("expected short, tail, sparse, spaced or cluster"),
    };
    let mut storage = vec![b'A'; size + 1];
    let input = &mut storage[1..];
    for chunk in input.chunks_mut(stride) {
        let n = chunk.len().min(period.len());
        chunk[..n].copy_from_slice(&period[..n]);
    }
    // Give all long buffers the same three-byte suffix.
    if size > 17 {
        input[65536..].copy_from_slice(b"A\nB");
    }
    let input = &*input;
    let expected = input.split(|&b| b == b'\n').count() - 1;
    let calls = (32 * 1024 * 1024 / size).min(2_000_000);
    for _ in 0..(calls / 16) {
        assert_eq!(scan(black_box(input), black_box(10)), expected);
    }
    let mut sum = 0;
    let start = Instant::now();
    for _ in 0..calls {
        sum += scan(black_box(input), black_box(10));
    }
    let ns = start.elapsed().as_nanos();
    assert_eq!(sum, expected * calls);
    println!("{size},{calls},{expected},{sum},{ns}");
}
