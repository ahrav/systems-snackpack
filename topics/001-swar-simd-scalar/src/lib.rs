//! Count byte matches with a byte loop, packed integers or 128-bit vectors.
//!
//! A candidate mask needs rechecks. An exact mask contributes one bit per match.
//! Run `cargo run --example count_eq` for the adjacent-byte counterexample.
//!
//! # Examples
//!
//! ```
//! use systems_snackpack_topic_001::{count_eq_neon, count_eq_scalar};
//!
//! let input = b"bananas";
//! assert_eq!(count_eq_scalar(input, b'a'), 3);
//! assert_eq!(count_eq_neon(input, b'a'), 3);
//! ```

#![deny(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]

const ONES: u64 = 0x0101_0101_0101_0101;
const HIGHS: u64 = 0x8080_8080_8080_8080;

/// Counts bytes equal to `needle` with one comparison per input byte.
pub fn count_eq_scalar(input: &[u8], needle: u8) -> usize {
    input.iter().filter(|&&byte| byte == needle).count()
}

/// Counts bytes equal to `needle` with an eight-byte candidate prefilter.
///
/// The prefilter detects whether a word contains at least one matching byte.
/// It does not derive the count from the bit trick because borrows can mark a
/// neighboring byte. Candidate words use exact byte comparisons.
pub fn count_eq_swar_prefilter(input: &[u8], needle: u8) -> usize {
    let repeated = u64::from_ne_bytes([needle; 8]);
    let mut count = 0;
    let mut chunks = input.chunks_exact(8);

    for bytes in &mut chunks {
        let word = u64::from_ne_bytes(bytes.try_into().expect("eight-byte chunk"));
        if has_zero_byte(word ^ repeated) {
            count += bytes.iter().filter(|&&byte| byte == needle).count();
        }
    }

    count + count_eq_scalar(chunks.remainder(), needle)
}

/// Counts bytes equal to `needle` with AArch64 NEON when it is available.
///
/// Other targets, or AArch64 CPUs without NEON, use [`count_eq_scalar`].
pub fn count_eq_neon(input: &[u8], needle: u8) -> usize {
    #[cfg(target_arch = "aarch64")]
    {
        if std::arch::is_aarch64_feature_detected!("neon") {
            // SAFETY: runtime detection proves that the specialized function can execute.
            return unsafe { count_eq_neon_impl(input, needle) };
        }
    }

    count_eq_scalar(input, needle)
}

/// Counts matching lanes directly in full words, then scans the remaining bytes.
///
/// ```
/// use systems_snackpack_topic_001::count_eq_swar;
/// assert_eq!(count_eq_swar(b"\n\x0bA\nB\x8a\x0bC!", b'\n'), 2);
/// ```
pub fn count_eq_swar(input: &[u8], needle: u8) -> usize {
    let (words, tail) = input.as_chunks::<8>();
    let target = u64::from_le_bytes([needle; 8]);
    let mut count = 0;
    for &word in words {
        count += zero_mask(u64::from_le_bytes(word) ^ target).count_ones() as usize;
    }
    count + count_eq_scalar(tail, needle)
}

fn zero_mask(x: u64) -> u64 {
    const LOW: u64 = !HIGHS;
    // Each sum is at most 254. Restoring x also rejects a lane of 0x80.
    !(((x & LOW) + LOW) | x | LOW)
}

/// Counts with SSE2 on x86-64 or NEON on AArch64, with a byte-loop fallback.
pub fn count_eq_simd(input: &[u8], needle: u8) -> usize {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("sse2") {
        // SAFETY: the CPU supports the required instruction set.
        return unsafe { count_eq_sse2(input, needle) };
    }
    count_eq_neon(input, needle)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn count_eq_sse2(input: &[u8], needle: u8) -> usize {
    use core::arch::x86_64::{_mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_set1_epi8};

    let (blocks, tail) = input.as_chunks::<16>();
    let target = _mm_set1_epi8(needle as i8);
    let mut count = 0;
    for block in blocks {
        // SAFETY: each array supplies 16 initialized bytes. This load accepts any alignment.
        let bytes = unsafe { _mm_loadu_si128(block.as_ptr().cast()) };
        count += _mm_movemask_epi8(_mm_cmpeq_epi8(bytes, target)).count_ones() as usize;
    }
    count + count_eq_scalar(tail, needle)
}

fn has_zero_byte(word: u64) -> bool {
    word.wrapping_sub(ONES) & !word & HIGHS != 0
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn count_eq_neon_impl(input: &[u8], needle: u8) -> usize {
    use core::arch::aarch64::{vaddlvq_u8, vceqzq_u8, vdupq_n_u8, veorq_u8, vld1q_u8};

    let target = vdupq_n_u8(needle);
    let mut count = 0;
    let mut offset = 0;

    while offset + 16 <= input.len() {
        // SAFETY: the loop condition proves that 16 bytes start at `offset`.
        let bytes = unsafe { vld1q_u8(input.as_ptr().add(offset)) };
        let matches = vceqzq_u8(veorq_u8(bytes, target));
        count += usize::from(vaddlvq_u8(matches)) / 255;
        offset += 16;
    }

    count + count_eq_scalar(&input[offset..], needle)
}

#[cfg(test)]
mod tests {
    use super::{count_eq_neon, count_eq_scalar, count_eq_swar_prefilter};

    #[test]
    fn variants_match_for_empty_and_short_inputs() {
        for input in [b"".as_slice(), b"a", b"bananas", b"abcdefgh"] {
            for needle in [0, b'a', b'n', 255] {
                let expected = count_eq_scalar(input, needle);
                assert_eq!(count_eq_swar_prefilter(input, needle), expected);
                assert_eq!(count_eq_neon(input, needle), expected);
            }
        }
    }

    #[test]
    fn variants_match_for_deterministic_data() {
        let input: Vec<u8> = (0..4099).map(|index| (index * 37 % 251) as u8).collect();
        for needle in [0, 1, 17, 250, 255] {
            let expected = count_eq_scalar(&input, needle);
            assert_eq!(count_eq_swar_prefilter(&input, needle), expected);
            assert_eq!(count_eq_neon(&input, needle), expected);
        }
    }
}

#[cfg(test)]
mod exact_tests {
    use super::*;

    #[test]
    fn adjacent_lanes() {
        for pair in 0..=u16::MAX {
            let [a, b] = pair.to_le_bytes();
            let input = [a, b, 0x80, 0xff, 3, 1, 1, 1];
            let x = u64::from_le_bytes(input);
            let expected = input.map(|v| if v == 0 { 0x80 } else { 0 });
            assert_eq!(zero_mask(x).to_le_bytes(), expected);
            assert_eq!(has_zero_byte(x), a == 0 || b == 0);
        }
        let x = u64::from_le_bytes(*b"\n\x0bA\nB\x8a\x0bC") ^ (ONES * 10);
        assert_eq!((x.wrapping_sub(ONES) & !x & HIGHS).count_ones(), 3);
        assert_eq!(zero_mask(x), 0x8000_0080);
    }

    fn check(input: &[u8]) {
        // A histogram derives all 256 answers without using any scan under test.
        let mut freq = [0usize; 256];
        for &byte in input {
            freq[usize::from(byte)] += 1;
        }
        for n in 0..=u8::MAX {
            let expected = freq[usize::from(n)];
            assert_eq!(count_eq_scalar(input, n), expected);
            assert_eq!(count_eq_swar_prefilter(input, n), expected);
            assert_eq!(count_eq_swar(input, n), expected);
            assert_eq!(count_eq_simd(input, n), expected);
        }
    }

    #[test]
    fn lengths_offsets_and_dense_blocks() {
        let data: Vec<_> = (0u8..=255).map(|i| i.wrapping_mul(73)).collect();
        for start in 0..16 {
            for len in 0..=65 {
                check(&data[start..start + len]);
            }
        }
        check(&[0xff; 4099]);
        check(&[10, 11, 10, 11, 10, 11, 10, 10].repeat(513));
    }
}
