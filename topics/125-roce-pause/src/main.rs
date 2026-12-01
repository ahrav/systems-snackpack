//! Compare shared and per-output queues under a link-local pause.
//! Run `cargo run -p topic125-roce-pause` for the four-frame trace.
use std::collections::VecDeque;
use std::io::{self, BufRead};

/// Trace one service opportunity per tick. Frame IDs are their arrival indices.
/// All H frames become eligible at release. All F frames are eligible at tick zero.
fn departures(input: &[u8], release: usize, split: bool) -> Vec<(usize, usize)> {
    let mut queues = [VecDeque::new(), VecDeque::new()];
    for (id, &dest) in input.iter().enumerate() {
        let index = usize::from(split && dest == b'F');
        queues[index].push_back(id);
    }
    let mut sent = Vec::new();
    for tick in 0..release + input.len() {
        let candidate = queues
            .iter()
            .enumerate()
            .filter_map(|(q, frames)| Some((*frames.front()?, q)))
            .filter(|&(id, _)| input[id] == b'F' || tick >= release)
            .min();
        if let Some((id, q)) = candidate {
            queues[q].pop_front();
            sent.push((tick, id));
        }
    }
    sent
}

/// Upstream backpressure on the same FIFO. The sender has unlimited H traffic.
/// Each tick serves the head, admits one frame if permitted, then updates pause.
/// Control takes effect next tick. Headroom and wire delays are outside this model.
fn upstream_trace(release: usize, ticks: usize) -> Vec<(usize, bool)> {
    let mut fifo = VecDeque::from(*b"HFHF");
    let mut paused = false;
    let mut trace = Vec::new();
    for tick in 0..ticks {
        if fifo.front().is_some_and(|&d| d == b'F' || tick >= release) {
            fifo.pop_front();
        }
        if !paused {
            fifo.push_back(b'H');
        }
        if fifo.len() >= 5 {
            paused = true;
        } else if fifo.len() <= 2 {
            paused = false;
        }
        trace.push((fifo.len(), paused));
    }
    trace
}

/// A one-slot ring. Each resident frame needs one free slot at its successor,
/// then leaves the ring on its next service. Reserve before releasing a slot.
fn ring_can_move(full: [bool; 3]) -> bool {
    (0..3).any(|i| full[i] && !full[(i + 1) % 3])
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--batch") {
        // One trusted fixture per line: an H/F string and a release tick.
        for line in io::stdin().lock().lines() {
            let line = line.expect("read fixture");
            let (input, tick) = line.split_once(' ').expect("input and release");
            for split in [false, true] {
                let trace = departures(input.as_bytes(), tick.parse().unwrap(), split);
                println!("{trace:?}");
            }
        }
        return;
    }
    for release in [0, 4, 8] {
        for split in [false, true] {
            println!(
                "HFHF release={release} split={split} (tick, zero-based frame) {:?}",
                departures(b"HFHF", release, split)
            );
        }
    }
    println!(
        "FIFO after each tick (occupancy, pause upstream) {:?}",
        upstream_trace(4, 8)
    );
    for full in [[true; 3], [true, false, true]] {
        println!("ring occupancy {full:?} can move {}", ring_can_move(full));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_preserves_fifo_order_within_each_output() {
        assert_eq!(
            departures(b"HFHF", 4, true),
            [(0, 1), (1, 3), (4, 0), (5, 2)]
        );
    }

    #[test]
    fn upstream_pause_outlasts_downstream_pause_until_low_water() {
        assert_eq!(
            upstream_trace(4, 8),
            [
                (5, true),
                (5, true),
                (5, true),
                (5, true),
                (4, true),
                (3, true),
                (2, false),
                (2, false)
            ]
        );
        assert_eq!(upstream_trace(0, 8), [(4, false); 8]);
    }

    #[test]
    fn empty_and_full_rings_need_distinct_diagnoses() {
        for mask in 0..8 {
            let full = [1, 2, 4].map(|bit| mask & bit != 0);
            assert_eq!(ring_can_move(full), (1..7).contains(&mask));
        }
    }
}
