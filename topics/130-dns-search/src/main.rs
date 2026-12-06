//! Predict the search prefix for a two-dot name, three suffixes and NXDOMAIN misses.

/// Candidate 0 is the name as written. Bits 1 through 3 represent the suffixes.
fn predict(ndots: u8, absolute: bool, records: u8) -> (Vec<u8>, Option<u8>) {
    let order: &[u8] = if absolute {
        &[0]
    } else if 2 >= ndots {
        &[0, 1, 2, 3]
    } else {
        &[1, 2, 3, 0]
    };
    let mut questions = Vec::new();
    for &id in order {
        questions.push(id);
        if records & (1 << id) != 0 {
            return (questions, Some(id));
        }
    }
    (questions, None)
}

fn main() {
    for records in 0..16 {
        for ndots in [1, 2, 3, 5] {
            for absolute in [false, true] {
                let (questions, hit) = predict(ndots, absolute, records);
                let path: String = questions.iter().map(|i| char::from(b'0' + i)).collect();
                let answer =
                    hit.map_or_else(|| "missing".into(), |i| format!("192.0.2.{}", 10 * (1 + i)));
                println!("{records} {ndots} {} {path} {answer}", u8::from(absolute));
            }
        }
    }
}

#[test]
fn threshold_changes_the_destination() {
    assert_eq!(predict(3, false, 3), (vec![1], Some(1)));
    assert_eq!(predict(2, false, 3), (vec![0], Some(0)));
}

#[test]
fn only_absolute_suppresses_fallback() {
    assert_eq!(predict(2, false, 2), (vec![0, 1], Some(1)));
    assert_eq!(predict(2, true, 2), (vec![0], None));
    assert_eq!(predict(5, false, 0), (vec![1, 2, 3, 0], None));
}
