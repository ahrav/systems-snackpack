//! Cooperative release of slot 7. Run with `cargo run -p topic124-rdma-lifetimes`.
//! Each input line describes events for two already accepted writes on distinct QPs.
//! The printed bits report B's reuse decision after each event.
use std::collections::BTreeSet;
use std::io::{self, BufRead};

type WorkId = (u32, u64);

#[derive(Default)]
struct Writer {
    generation: u64,
    closed: bool,
    failed: bool,
    pending: BTreeSet<WorkId>,
}

impl Writer {
    // Calls model serialized admission and CQ handling for a single grant.
    fn admit(&mut self, id: WorkId) -> bool {
        !self.closed && !self.failed && self.pending.insert(id)
    }

    fn complete(&mut self, id: WorkId, success: bool) {
        if !self.pending.remove(&id) || !success {
            self.failed = true;
        }
    }

    fn release(&self) -> Option<u64> {
        (self.closed && self.pending.is_empty() && !self.failed).then_some(self.generation)
    }
}

#[derive(Default)]
struct Slot {
    generation: u64,
    released: bool,
    local_done: bool,
}

impl Slot {
    fn receive(&mut self, release: u64) {
        self.released |= release == self.generation;
    }

    fn reusable(&self) -> bool {
        self.released && self.local_done
    }
}

fn replay(events: &str) -> String {
    let mut writer = Writer {
        generation: 41,
        ..Writer::default()
    };
    let mut slot = Slot {
        generation: 41,
        ..Slot::default()
    };
    // Both queue pairs use the same application WR number.
    let first = (0, 17);
    let second = (1, 17);
    assert!(writer.admit(first) && writer.admit(second));
    let mut decisions = String::new();
    for event in events.chars() {
        match event {
            'a' => writer.complete(first, true),
            'b' => writer.complete(second, true),
            'e' => writer.complete(first, false),
            'c' => writer.closed = true,
            'l' => slot.local_done = true,
            's' => slot.receive(40),
            'r' => {
                if let Some(release) = writer.release() {
                    slot.receive(release);
                }
            }
            _ => panic!("unrecognized trace event {event}"),
        }
        decisions.push(if slot.reusable() { '1' } else { '0' });
    }
    decisions
}

fn main() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--stdin") {
        for trace in io::stdin().lock().lines() {
            println!("{}", replay(&trace?));
        }
    } else {
        let trace = "bclrsar";
        println!("events {trace}\nreuse  {}", replay(trace));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closure_excludes_late_admission() {
        let mut writer = Writer {
            generation: 41,
            ..Writer::default()
        };
        assert!(writer.admit((1, 9)));
        writer.closed = true;
        assert!(!writer.admit((2, 9)));
        assert_eq!(writer.release(), None);
        writer.complete((1, 9), true);
        assert_eq!(writer.release(), Some(41));
    }

    #[test]
    fn error_or_unmatched_completion_holds_slot() {
        assert_eq!(replay("beclr"), "00000");
        assert_eq!(replay("abbclr"), "000000");
    }

    #[test]
    fn duplicate_old_release_cannot_open_next_generation() {
        let mut next = Slot {
            generation: 42,
            local_done: true,
            released: false,
        };
        next.receive(41);
        next.receive(41);
        assert!(!next.reusable());
    }
}
