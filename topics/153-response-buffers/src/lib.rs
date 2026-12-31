//! A single event loop owns two connections, each with two response streams.
//! Run `cargo run --example pressure -p response-buffers`.
//!
//! Every live allocation holds one charge across all three budgets. Moving a
//! chunk between queues and sharing a slice with the writer preserve the charge.
//!
//! ```
//! use response_buffers::{Pool, Stream::A};
//! let pool = Pool::<16384>::new(2);
//! let chunk = pool.build(A, |dst| dst.fill(7)).unwrap();
//! let last = chunk.tail(16383);
//! drop(chunk);
//! pool.reset(A);
//! assert_eq!(last.bytes(), &[7]);
//! assert_eq!(pool.held(), 16384);
//! drop(last);
//! assert_eq!(pool.held(), 0);
//! ```
use std::{cell::Cell, rc::Rc};

/// A and B share one connection. C and D share the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    /// Export.
    A,
    /// Status.
    B,
    /// Second connection, first stream.
    C,
    /// Second connection, second stream.
    D,
}

#[derive(Default)]
struct Ledger {
    used: Cell<[usize; 4]>,
    closed: Cell<[bool; 4]>,
}

/// A five-slot process budget with three slots per connection.
pub struct Pool<const N: usize> {
    book: Rc<Ledger>,
    limit: usize,
}

impl<const N: usize> Pool<N> {
    /// Choose a stream limit in 1..=3. Panics for invalid limits or slot sizes.
    pub fn new(limit: usize) -> Self {
        assert!((1..=3).contains(&limit) && N > 0 && N <= usize::MAX / 5);
        Self {
            book: Rc::default(),
            limit,
        }
    }

    /// Reserve all budgets before calling the producer. Refusal runs no producer.
    pub fn build(&self, stream: Stream, fill: impl FnOnce(&mut [u8])) -> Option<Chunk> {
        let i = stream as usize;
        let mut used = self.book.used.get();
        // Adjacent stream IDs share a connection. Toggling bit zero selects its peer.
        if self.book.closed.get()[i]
            || used[i] >= self.limit
            || used[i] + used[i ^ 1] >= 3
            || used.iter().sum::<usize>() >= 5
        {
            return None;
        }
        used[i] += 1;
        self.book.used.set(used);
        let charge = Charge(Rc::clone(&self.book), i);
        let mut data = vec![0; N].into_boxed_slice();
        fill(&mut data);
        Some(Chunk {
            storage: Rc::new(Storage {
                data,
                _charge: charge,
            }),
            start: 0,
        })
    }

    /// Stop new production. Owners must drop queued chunks and finish writer cleanup.
    pub fn reset(&self, stream: Stream) {
        let mut closed = self.book.closed.get();
        closed[stream as usize] = true;
        self.book.closed.set(closed);
    }

    /// Charged payload bytes, including unfinished fills and writer views.
    pub fn held(&self) -> usize {
        self.book.used.get().iter().sum::<usize>() * N
    }
}

struct Charge(Rc<Ledger>, usize);
impl Drop for Charge {
    fn drop(&mut self) {
        let mut used = self.0.used.get();
        used[self.1] -= 1;
        self.0.used.set(used);
    }
}

struct Storage {
    // Field order releases the payload before returning the reservation.
    data: Box<[u8]>,
    _charge: Charge,
}

/// A view of one allocation. Each view keeps the same reservation alive.
pub struct Chunk {
    storage: Rc<Storage>,
    start: usize,
}

impl Chunk {
    /// Retain the suffix after a short write. Panics past the end of the view.
    pub fn tail(&self, sent: usize) -> Self {
        assert!(sent <= self.bytes().len());
        Self {
            storage: Rc::clone(&self.storage),
            start: self.start + sent,
        }
    }

    /// Read the bytes still visible through this view.
    pub fn bytes(&self) -> &[u8] {
        &self.storage.data[self.start..]
    }
}

#[cfg(test)]
mod tests {
    use super::{Pool, Stream::*};

    #[test]
    fn reset_keeps_last_byte_charged() {
        let p = Pool::<16384>::new(2);
        let writer = p.build(A, |b| b[16383] = 9).unwrap().tail(16383);
        let queued = p.build(A, |_| {}).unwrap();
        let b1 = p.build(B, |_| {}).unwrap();
        assert!(p.build(B, |_| panic!()).is_none());
        assert_eq!(p.held(), 49152);
        p.reset(A);
        drop(queued);
        assert_eq!(p.held(), 32768);
        assert!(p.build(A, |_| panic!()).is_none());
        let b2 = p.build(B, |_| {}).unwrap();
        assert_eq!(p.held(), 49152);
        assert_eq!(writer.bytes(), &[9]);
        drop(writer);
        assert_eq!(p.held(), 32768);
        drop((b1, b2));
        assert_eq!(p.held(), 0);
    }

    #[test]
    fn second_connection_waits_for_the_last_view() {
        let p = Pool::<4>::new(2);
        let held = [A, B, C, D].map(|s| p.build(s, |_| {}).unwrap());
        let first = p.build(A, |_| {}).unwrap();
        let view = first.tail(3);
        assert_eq!(p.held(), 20);
        drop(first);
        assert!(p.build(C, |_| panic!()).is_none());
        drop(view);
        let next = p.build(C, |_| {}).unwrap();
        assert_eq!(p.held(), 20);
        drop((held, next));
        assert_eq!(p.held(), 0);
    }

    #[test]
    fn failed_fill_rolls_back_after_nested_admission() {
        let p = Pool::<8>::new(1);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            p.build(A, |_| {
                assert_eq!(p.held(), 8);
                assert!(p.build(A, |_| panic!()).is_none());
                panic!("producer failed");
            })
        }));
        assert!(result.is_err());
        assert_eq!(p.held(), 0);
        assert!(p.build(A, |_| {}).is_some());
    }
}
