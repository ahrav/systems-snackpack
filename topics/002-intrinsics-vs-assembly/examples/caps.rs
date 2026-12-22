//! Compare two unsigned pixel limits. Only the final image matters. Slice lengths must match.
//! `cargo run --release --example caps` checks each method; `<method> <bytes> <reps>` times one.

use std::hint::black_box;
use std::time::Instant;

const SENSOR: u8 = 200;
const EXPORT: u8 = 180;
type Kernel = fn(&[u8], &mut [u8]);

fn pixels(src: &[u8], dst: &mut [u8]) {
    for (&x, y) in src.iter().zip(dst) {
        *y = x.min(SENSOR).min(EXPORT);
    }
}

#[inline(never)]
fn plain(src: &[u8], dst: &mut [u8]) {
    assert_eq!(src.len(), dst.len());
    pixels(src, dst);
}

#[cfg(any(
    all(target_arch = "aarch64", target_feature = "neon"),
    all(target_arch = "x86_64", target_feature = "sse2")
))]
mod simd {
    use super::*;
    #[cfg(target_arch = "aarch64")]
    use std::arch::aarch64::{
        uint8x16_t as V, vdupq_n_u8 as splat, vld1q_u8 as load, vminq_u8 as min, vst1q_u8 as store,
    };
    use std::arch::asm;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::{
        __m128i as V, _mm_loadu_si128 as load, _mm_min_epu8 as min, _mm_set1_epi8 as splat,
        _mm_storeu_si128 as store,
    };

    #[inline]
    fn hand(mut x: V, limit: V) -> V {
        // SAFETY: The compile-time feature selects an unsigned register-only minimum.
        // Only x changes. No memory, stack, flags, calls or other side effects.
        unsafe {
            #[cfg(target_arch = "aarch64")]
            asm!("umin {x:v}.16b, {x:v}.16b, {c:v}.16b",
                 x = inout(vreg) x, c = in(vreg) limit,
                 options(pure, nomem, nostack, preserves_flags));
            #[cfg(target_arch = "x86_64")]
            asm!("pminub {x}, {c}",
                 x = inout(xmm_reg) x, c = in(xmm_reg) limit,
                 options(pure, nomem, nostack, preserves_flags));
        }
        x
    }

    #[inline]
    fn blocks(src: &[u8], dst: &mut [u8], f: impl Fn(V, V, V) -> V) {
        assert_eq!(src.len(), dst.len());
        let (input, tail) = src.as_chunks::<16>();
        let (output, rest) = dst.as_chunks_mut::<16>();
        // SAFETY: NEON or SSE2 is enabled for this entire build. Each disjoint block has 16 valid
        // bytes. The instructions accept unaligned addresses. SSE2 splats keep the u8 bit pattern.
        unsafe {
            let a = splat(SENSOR as _);
            let b = splat(EXPORT as _);
            for (s, d) in input.iter().zip(output) {
                let x = load(s.as_ptr().cast());
                store(d.as_mut_ptr().cast(), f(x, a, b));
            }
        }
        pixels(tail, rest);
    }

    #[inline(never)]
    pub(super) fn intrinsic(src: &[u8], dst: &mut [u8]) {
        // SAFETY: NEON or SSE2 is enabled for this entire build.
        blocks(src, dst, |x, a, b| unsafe { min(min(x, a), b) });
    }

    #[inline(never)]
    pub(super) fn separate(src: &[u8], dst: &mut [u8]) {
        blocks(src, dst, |x, a, b| hand(hand(x, a), b));
    }

    #[inline(never)]
    pub(super) fn fused(src: &[u8], dst: &mut [u8]) {
        const { assert!(EXPORT <= SENSOR) };
        blocks(src, dst, |x, _, b| hand(x, b));
    }
}

#[cfg(any(
    all(target_arch = "aarch64", target_feature = "neon"),
    all(target_arch = "x86_64", target_feature = "sse2")
))]
const METHODS: &[(&str, Kernel)] = &[
    ("plain", plain),
    ("intrinsic", simd::intrinsic),
    ("separate", simd::separate),
    ("fused", simd::fused),
];
#[cfg(not(any(
    all(target_arch = "aarch64", target_feature = "neon"),
    all(target_arch = "x86_64", target_feature = "sse2")
)))]
const METHODS: &[(&str, Kernel)] = &[("plain", plain)];

fn oracle(x: u8) -> u8 {
    match x {
        0..=179 => x,
        _ => 180,
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    if let Some(name) = args.next() {
        let n: usize = args.next().unwrap().parse().unwrap();
        let reps: usize = args.next().unwrap().parse().unwrap();
        let &(_, apply) = METHODS.iter().find(|&&(id, _)| id == name).unwrap();
        let src: Vec<u8> = (0..n).map(|i| (i * 73 + 19) as u8).collect();
        let mut dst = vec![0; n];
        let run = black_box(apply);
        for _ in 0..(reps / 10).max(1) {
            run(black_box(&src), black_box(&mut dst));
        }
        let start = Instant::now();
        for _ in 0..reps {
            run(black_box(&src), black_box(&mut dst));
        }
        let ns = start.elapsed().as_nanos();
        assert!(src.iter().zip(&dst).all(|(&x, &y)| y == oracle(x)));
        let sum: u64 = dst.into_iter().map(u64::from).sum();
        println!("{name},{n},{reps},{ns},{sum}");
    } else {
        let src = [0, 127, 128, 179, 180, 181, 200, 255].repeat(2);
        for &(id, apply) in METHODS {
            let mut dst = [0; 16];
            apply(&src, &mut dst);
            assert!(src.iter().zip(dst).all(|(&x, y)| y == oracle(x)));
            println!("{id} {:?}", &dst[..8]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_in_every_lane_and_tail_slot() {
        for &(_, apply) in METHODS {
            for base in 0..=255u8 {
                let src: [u8; 31] = std::array::from_fn(|i| base.wrapping_add(i as u8));
                let mut dst = [0; 31];
                apply(&src, &mut dst);
                assert_eq!(dst, src.map(oracle));
            }
        }
    }

    #[test]
    fn offsets_tails_and_guards() {
        let src: Vec<u8> = (0..512).map(|i| (i * 73 + 19) as u8).collect();
        for &(id, apply) in METHODS {
            for n in (0..=65).chain([127, 128, 129, 255, 256, 257]) {
                for offset in 0..16 {
                    let start = 16 - offset;
                    let input = &src[offset..offset + n];
                    let mut dst = [231; 320];
                    apply(input, &mut dst[start..start + n]);
                    let mut expected = [231; 320];
                    for (i, &v) in input.iter().enumerate() {
                        expected[start + i] = oracle(v);
                    }
                    assert_eq!(dst, expected, "{id} length {n} offset {offset}");
                }
            }
        }
    }

    #[test]
    fn unequal_lengths_panic() {
        for &(id, apply) in METHODS {
            for len in [15, 17] {
                let call = move || apply(&[0; 16], &mut [0; 17][..len]);
                let outcome = std::panic::catch_unwind(call);
                assert!(outcome.is_err(), "{id} destination {len}");
            }
        }
    }
}
