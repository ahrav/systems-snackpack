//! Integer-time model of a quote RPC. Run with `cargo run -p topic131-rpc-deadlines`.
//! The gateway checks at dispatch. The price worker checks at admission and chunk boundaries.

use std::io::{self, BufRead};

#[derive(Clone, Copy)]
struct Quote {
    parent: u64,
    send: u64,
    reserve: u64,
    cap: u64,
    transit: u64,
    queue: u64,
    work: u64,
    stop_notice: u64,
    chunk: u64,
}

#[derive(Debug, PartialEq, Eq)]
struct Trace {
    offered: u64,
    started: bool,
    end: u64,
    outcome: &'static str,
}

impl Quote {
    fn trace(self) -> Trace {
        let offered = self
            .parent
            .saturating_sub(self.send)
            .saturating_sub(self.reserve)
            .min(self.cap);
        if offered == 0 {
            return Trace {
                offered,
                started: false,
                end: self.send,
                outcome: "skip",
            };
        }
        let receipt = self.send + self.transit;
        let expires = receipt + offered;
        let start = receipt + self.queue;
        let stop = expires.min(self.stop_notice);
        let finish = start + self.work;
        let end = if start < stop {
            let chunks = (stop - start).div_ceil(self.chunk);
            (start + chunks * self.chunk).min(finish)
        } else {
            start
        };
        let outcome = if end < stop {
            "ok"
        } else if self.stop_notice < expires {
            "cancel"
        } else {
            "expired"
        };
        Trace {
            offered,
            started: start < stop && self.work > 0,
            end,
            outcome,
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--batch") {
        for line in io::stdin().lock().lines() {
            let line = line.expect("read case");
            // External input is bounded to u32. All timeline arithmetic uses u64.
            let v = line
                .split_whitespace()
                .map(|s| u64::from(s.parse::<u32>().expect("unsigned millisecond value")))
                .collect::<Vec<_>>();
            let &[
                parent,
                send,
                reserve,
                cap,
                transit,
                queue,
                work,
                stop_notice,
                chunk,
            ] = v.as_slice()
            else {
                panic!("expected nine integers");
            };
            assert!(chunk > 0, "chunk must be positive");
            let trace = Quote {
                parent,
                send,
                reserve,
                cap,
                transit,
                queue,
                work,
                stop_notice,
                chunk,
            }
            .trace();
            println!(
                "{} {} {} {}",
                trace.offered,
                u8::from(trace.started),
                trace.end,
                trace.outcome
            );
        }
        return;
    }
    println!("{:?}", example().trace());
}

fn example() -> Quote {
    Quote {
        parent: 120,
        send: 50,
        reserve: 10,
        cap: 80,
        transit: 0,
        queue: 15,
        work: 90,
        stop_notice: 82,
        chunk: 8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_releases_at_next_checkpoint() {
        assert_eq!(
            example().trace(),
            Trace {
                offered: 60,
                started: true,
                end: 89,
                outcome: "cancel"
            }
        );
    }

    #[test]
    fn equality_at_admission_skips_work() {
        let q = Quote {
            queue: 60,
            stop_notice: 200,
            ..example()
        };
        assert_eq!(
            q.trace(),
            Trace {
                offered: 60,
                started: false,
                end: 110,
                outcome: "expired"
            }
        );
    }

    #[test]
    fn prior_notice_and_zero_offer() {
        assert!(
            !Quote {
                stop_notice: 50,
                ..example()
            }
            .trace()
            .started
        );
        assert_eq!(
            Quote {
                send: 110,
                ..example()
            }
            .trace()
            .offered,
            0
        );
    }
}
