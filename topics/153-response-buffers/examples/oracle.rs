//! Replay every length-six history. Count owners independently of the ledger.
use response_buffers::{
    Pool,
    Stream::{self, *},
};

fn permitted(owners: &[Stream], next: Stream, limit: usize, reset: bool) -> bool {
    let first = |s| matches!(s, A | B);
    let same = owners.iter().filter(|&&s| s == next).count();
    let connection = owners.iter().filter(|&&s| first(s) == first(next)).count();
    !(reset && next == A) && owners.len() < 5 && connection < 3 && same < limit
}

fn check(mut word: usize, limit: usize) {
    let p = Pool::<4>::new(limit);
    let mut actual = Vec::new();
    let mut expected = Vec::new();
    let mut reset = false;
    for _ in 0..6 {
        let event = word % 8;
        word /= 8;
        match event {
            0..=3 => {
                let s = [A, B, C, D][event];
                let accept = permitted(&expected, s, limit, reset);
                let chunk = p.build(s, |dst| {
                    assert!(accept);
                    dst.fill(s as u8);
                });
                assert_eq!(chunk.is_some(), accept);
                if accept {
                    actual.push(chunk.unwrap());
                    expected.push(s);
                }
            }
            4 if !expected.is_empty() => {
                actual.remove(0);
                expected.remove(0);
            }
            5 if !expected.is_empty() => {
                let head = &actual[0];
                actual[0] = head.tail(head.bytes().len() - 1);
            }
            6 => {
                p.reset(A);
                reset = true;
            }
            7 => {
                actual.pop();
                expected.pop();
            }
            _ => {}
        }
        assert_eq!(p.held(), 4 * expected.len());
        for (chunk, s) in actual.iter().zip(&expected) {
            assert_eq!(chunk.bytes()[0], *s as u8);
        }
    }
    drop(actual);
    assert_eq!(p.held(), 0);
}

fn main() {
    let histories = 8usize.pow(6);
    for limit in [2, 3] {
        for word in 0..histories {
            check(word, limit);
        }
    }
    println!("{} histories passed", 2 * histories);
}
