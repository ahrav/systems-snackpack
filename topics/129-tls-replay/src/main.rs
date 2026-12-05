//! Count early admissions separately from reservations. Run with
//! `cargo run -p topic129-tls-replay`. Each event is one atomic step.
//! All events carry the same caller, request and operation ID.
#[derive(Debug, Copy, Clone)]
enum Policy {
    Local,
    Shared,
    AOnly,
    Decline,
}
use Policy::*;

#[derive(Copy, Clone, PartialEq)]
enum Event {
    A,
    B,
    Retry,
}
use Event::*;

#[derive(Default, Debug, PartialEq)]
struct Counts {
    early: usize,
    seats: usize,
    reply: Option<usize>,
}

fn simulate(events: &[Event], policy: Policy, remember: bool) -> Counts {
    let mut spent = [false; 2];
    let mut saved = None;
    let mut out = Counts::default();
    for &event in events {
        if event != Retry {
            let store = match (policy, event) {
                (Decline, _) | (AOnly, B) => continue,
                (Local, B) => 1,
                _ => 0,
            };
            if spent[store] {
                continue;
            }
            spent[store] = true;
            out.early += 1;
        }
        let seat = saved.unwrap_or_else(|| {
            out.seats += 1;
            if remember {
                saved = Some(out.seats);
            }
            out.seats
        });
        if event == Retry {
            out.reply = Some(seat);
        }
    }
    out
}

fn main() {
    for policy in [Local, Shared, AOnly, Decline] {
        for remember in [false, true] {
            let out = simulate(&[A, B, Retry], policy, remember);
            println!("{policy:?} remember={remember} {out:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Count distinct eligible domains directly from the input, without a ticket store.
    fn admissions(trace: &[Event], policy: Policy) -> usize {
        let a = trace.contains(&A);
        let b = trace.contains(&B);
        match policy {
            Local => usize::from(a) + usize::from(b),
            Shared => usize::from(a || b),
            AOnly => usize::from(a),
            Decline => 0,
        }
    }

    #[test]
    fn all_short_traces() {
        let mut checks = 0;
        for len in 0..=6 {
            for mut code in 0..3usize.pow(len) {
                let trace: Vec<_> = (0..len)
                    .map(|_| {
                        let event = [A, B, Retry][code % 3];
                        code /= 3;
                        event
                    })
                    .collect();
                let retries = trace.iter().filter(|&&e| e == Retry).count();
                for policy in [Local, Shared, AOnly, Decline] {
                    let early = admissions(&trace, policy);
                    for remember in [false, true] {
                        let cap = if remember { 1 } else { usize::MAX };
                        let seats = cap.min(early + retries);
                        let reply = trace
                            .iter()
                            .rposition(|&e| e == Retry)
                            .map(|i| cap.min(admissions(&trace[..i], policy) + retries));
                        assert_eq!(
                            simulate(&trace, policy, remember),
                            Counts {
                                early,
                                seats,
                                reply
                            }
                        );
                        checks += 1;
                    }
                }
            }
        }
        assert_eq!(checks, 8744);
    }
}
