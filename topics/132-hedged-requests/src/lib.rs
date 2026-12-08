//! Timing and occupancy for one successful, version-checked read.
//! Run `cargo test -p topic132-hedged-requests` for the independent tick oracle.

/// Times are milliseconds. Work adds the occupied time on both replicas.
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    /// Time from the first launch to the first acceptable reply.
    pub reply: u64,
    /// Total occupied worker-milliseconds until both attempts terminate.
    pub work: u64,
    /// Number of replica attempts launched.
    pub attempts: u8,
}

/// Computes one isolated read. Durations and the cancellation lag are nonnegative.
/// A primary reply at the launch threshold suppresses the backup.
/// A losing worker stops at natural completion or effective cancellation.
///
/// ```
/// use topic132_hedged_requests::read;
/// let result = read(40, 4, Some(8), 12);
/// assert_eq!((result.reply, result.work, result.attempts), (12, 28, 2));
/// ```
pub fn read(primary: u32, backup: u32, delay: Option<u32>, lag: u32) -> Outcome {
    let a = u64::from(primary);
    let Some(start) = delay.filter(|d| *d < primary).map(u64::from) else {
        return Outcome {
            reply: a,
            work: a,
            attempts: 1,
        };
    };
    let b = u64::from(backup);
    let reply = a.min(start + b);
    let stop = reply + u64::from(lag);
    Outcome {
        reply,
        work: a.min(stop) + b.min(stop - start),
        attempts: 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Integrate occupancy one integer interval at a time. A duration of zero
    // completes at launch. At a boundary, retire completions before timers.
    fn ticks(primary: u32, backup: u32, delay: Option<u32>, lag: u32) -> Outcome {
        let mut remaining = [Some(primary), None];
        let mut reply = None;
        let mut attempts = 1;
        let mut work = 0;
        for time in 0u64.. {
            if remaining.contains(&Some(0)) {
                reply.get_or_insert(time);
            }
            if reply.is_none() && delay.map(u64::from) == Some(time) {
                remaining[1] = Some(backup);
                attempts += 1;
                if backup == 0 {
                    reply = Some(time);
                }
            }
            if let Some(won) = reply
                && (time - won == u64::from(lag) || remaining.iter().flatten().all(|&v| v == 0))
            {
                return Outcome {
                    reply: won,
                    work,
                    attempts,
                };
            }
            for left in remaining.iter_mut().flatten() {
                if *left > 0 {
                    work += 1;
                    *left -= 1;
                }
            }
        }
        unreachable!()
    }

    #[test]
    fn agrees_with_occupancy_integration() {
        let mut checked = 0;
        for a in 0..=12 {
            for b in 0..=12 {
                for delay in (0..=12).map(Some).chain([None]) {
                    for lag in 0..=12 {
                        assert_eq!(
                            read(a, b, delay, lag),
                            ticks(a, b, delay, lag),
                            "primary={a} backup={b} delay={delay:?} lag={lag}"
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, 30_758);
    }

    #[test]
    fn accounts_for_the_full_input_range() {
        let max = u32::MAX;
        assert_eq!(read(max, max, Some(max - 1), max).work, 2 * u64::from(max));
    }
}
