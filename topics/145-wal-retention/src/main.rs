//! Compare acknowledgement gaps with the WAL range shared by logical slots.
//!
//! Use one primary snapshot with reserved or extended WAL and known positions.
//! Run `cargo run -p wal-retention`. Each interval ends at the same write LSN.
//! A distance in WAL bytes cannot tell how many files PostgreSQL will recycle.

const MIB: u64 = 1024 * 1024;

#[derive(Clone, Copy)]
struct LogicalSlot {
    restart: u64,
    confirmed: u64,
}

fn spans(head: u64, slots: &[LogicalSlot]) -> Option<(u64, u64)> {
    let mut oldest = head;
    let mut largest_gap = 0;
    for slot in slots {
        if slot.restart > slot.confirmed || slot.confirmed > head {
            return None;
        }
        oldest = oldest.min(slot.restart);
        largest_gap = largest_gap.max(head - slot.confirmed);
    }
    Some((largest_gap, head - oldest))
}

fn main() {
    let head = 256 * MIB;
    let a = LogicalSlot {
        restart: 64 * MIB,
        confirmed: 252 * MIB,
    };
    let b = LogicalSlot {
        restart: 160 * MIB,
        confirmed: 248 * MIB,
    };
    for (label, slots) in [
        ("A", &[a][..]),
        ("B", &[b][..]),
        ("A and B", &[a, b][..]),
        (
            "A confirms, same restart",
            &[
                LogicalSlot {
                    confirmed: head,
                    ..a
                },
                b,
            ][..],
        ),
        (
            "A restarts at head",
            &[
                LogicalSlot {
                    restart: head,
                    confirmed: head,
                },
                b,
            ][..],
        ),
    ] {
        let (gap, span) = spans(head, slots).expect("valid sample");
        println!(
            "{label}: largest acknowledgement gap {} MiB, shared restart span {} MiB",
            gap / MIB,
            span / MIB
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_every_pair_with_explicit_sets_of_byte_positions() {
        let head = 16;
        let slots: Vec<_> = (0..=head)
            .flat_map(|restart| {
                (restart..=head).map(move |confirmed| LogicalSlot { restart, confirmed })
            })
            .collect();
        assert_eq!(slots.len().pow(2), 23_409);
        for &a in &slots {
            for &b in &slots {
                let retained = (0..head)
                    .filter(|&i| i >= a.restart || i >= b.restart)
                    .count();
                let missing = (0..head)
                    .filter(|&i| i >= a.confirmed || i >= b.confirmed)
                    .count();
                assert_eq!(
                    spans(head, &[a, b]),
                    Some((missing as u64, retained as u64))
                );
            }
        }
    }

    #[test]
    fn acknowledgement_can_advance_without_freeing_any_bytes() {
        let mut a = LogicalSlot {
            restart: 64,
            confirmed: 128,
        };
        assert_eq!(spans(256, &[a]), Some((128, 192)));
        a.confirmed = 256;
        assert_eq!(spans(256, &[a]), Some((0, 192)));
    }

    #[test]
    fn oldest_slot_changes_only_when_restart_moves_past_its_peer() {
        let head = u64::MAX;
        let mut a = LogicalSlot {
            restart: 0,
            confirmed: head,
        };
        let b = LogicalSlot {
            restart: head - 96,
            confirmed: head - 8,
        };
        assert_eq!(spans(head, &[a, b, b]), Some((8, head)));
        a.restart = head;
        assert_eq!(spans(head, &[a, b]), Some((8, 96)));
    }

    #[test]
    fn invalid_samples_are_distinct_from_no_slots() {
        assert_eq!(spans(8, &[]), Some((0, 0)));
        assert_eq!(
            spans(
                8,
                &[LogicalSlot {
                    restart: 5,
                    confirmed: 4
                }]
            ),
            None
        );
        assert_eq!(
            spans(
                8,
                &[LogicalSlot {
                    restart: 5,
                    confirmed: 9
                }]
            ),
            None
        );
    }
}
