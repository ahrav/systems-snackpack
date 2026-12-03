//! Predict a duplex write-before-read cycle on an otherwise idle HTTP/2 connection.
//! Run with --grid to emit predictions for the independent frame test.

const CONNECTION: u32 = 65_535;

#[derive(Clone, Copy)]
struct Direction {
    bytes: u32,
    stream: u32,
}

impl Direction {
    fn remaining(self) -> u32 {
        self.bytes.saturating_sub(self.stream.min(CONNECTION))
    }
}

// Positive initial windows, no send queue, and immediate refill upon consumption.
// A writer that finishes can drain the other body in arbitrarily many chunks.
fn cycle(upload: Direction, response: Direction) -> bool {
    upload.remaining() > 0 && response.remaining() > 0
}

fn cases() -> impl Iterator<Item = Direction> {
    [7, 16_384, CONNECTION, 80_000]
        .into_iter()
        .flat_map(|stream| {
            let n = stream.min(CONNECTION);
            [0, n - 1, n, n + 1, 2 * n + 1]
                .into_iter()
                .map(move |bytes| Direction { bytes, stream })
        })
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--grid") {
        for a in cases() {
            for b in cases() {
                println!(
                    "{} {} {} {} {}",
                    a.stream,
                    a.bytes,
                    b.stream,
                    b.bytes,
                    u8::from(cycle(a, b))
                );
            }
        }
        return;
    }
    let b = Direction {
        bytes: 65_536,
        stream: CONNECTION,
    };
    for bytes in [65_535, 65_536] {
        let a = Direction { bytes, ..b };
        println!(
            "left=[{}, {}] deadlock={}",
            a.remaining(),
            b.remaining(),
            cycle(a, b)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_finisher_breaks_the_cycle() {
        let a = Direction {
            bytes: 7,
            stream: 7,
        };
        let b = Direction { bytes: 8, ..a };
        assert!(!cycle(a, b));
        assert!(!cycle(b, a));
        assert!(cycle(b, b));
    }

    #[test]
    fn larger_stream_still_shares_connection_limit() {
        let a = Direction {
            bytes: 65_536,
            stream: 80_000,
        };
        assert_eq!(a.remaining(), 1);
        assert!(cycle(a, a));
    }
}
