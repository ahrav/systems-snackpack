//! Compare the first word from the lesson and a 17-byte buffer with a matching tail.

use systems_snackpack_topic_001::{
    count_eq_scalar, count_eq_simd, count_eq_swar, count_eq_swar_prefilter,
};

fn main() {
    let word = b"\n\x0bA\nB\x8a\x0bC";
    let full = [word.as_slice(), word, b"\n"].concat();
    for input in [word.as_slice(), &full] {
        let counts = [
            count_eq_scalar,
            count_eq_swar_prefilter,
            count_eq_swar,
            count_eq_simd,
        ]
        .map(|count| count(input, b'\n'));
        println!("{} bytes: {counts:?}", input.len());
    }
}
