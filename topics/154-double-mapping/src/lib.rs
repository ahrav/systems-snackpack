//! Two-span input for a byte ring. Only completed bytes occupy slots.
//! Run `cargo test -p double-mapping` and compare with `examples/wrap.c`.
//!
//! ```
//! use double_mapping::Ring;
//! let mut q = Ring::new(8);
//! q.fill(&mut &b"12345"[..])?;
//! assert!(q.consume(5));
//! assert_eq!(q.fill(&mut &b"ABCDEFGH"[..])?, 8);
//! assert_eq!(q.data(), (&b"ABC"[..], &b"DEFGH"[..]));
//! # Ok::<(), std::io::Error>(())
//! ```
use std::io::{self, IoSliceMut, Read};

/// A single-owner FIFO. Equal read and write offsets can mean full or empty.
pub struct Ring {
    buf: Vec<u8>,
    head: usize,
    used: usize,
}

impl Ring {
    /// Creates an empty ring. Panics for zero capacity.
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0);
        Self {
            buf: vec![0; capacity],
            head: 0,
            used: 0,
        }
    }

    /// Offers free space once. Returns zero on a full ring without reading.
    /// A reader with the default vectored implementation can fill just the first span.
    pub fn fill(&mut self, input: &mut impl Read) -> io::Result<usize> {
        let c = self.buf.len();
        let free = c - self.used;
        if free == 0 {
            return Ok(0);
        }
        let start = (self.head + self.used) % c;
        let (left, right) = self.buf.split_at_mut(start);
        let first = free.min(right.len());
        let n = input.read_vectored(&mut [
            IoSliceMut::new(&mut right[..first]),
            IoSliceMut::new(&mut left[..free - first]),
        ])?;
        if n > free {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "excess byte count",
            ));
        }
        self.used += n;
        Ok(n)
    }

    /// Returns the published bytes in order. Either slice can be empty.
    pub fn data(&self) -> (&[u8], &[u8]) {
        let (left, right) = self.buf.split_at(self.head);
        let first = self.used.min(right.len());
        (&right[..first], &left[..self.used - first])
    }

    /// Frees a prefix. An excessive request leaves the queue unchanged.
    pub fn consume(&mut self, n: usize) -> bool {
        if n > self.used {
            return false;
        }
        self.head = (self.head + n) % self.buf.len();
        self.used -= n;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[test]
    fn short_wrap_and_full() {
        let mut q = Ring::new(8);
        q.fill(&mut &b"12345"[..]).unwrap();
        assert!(q.consume(5));
        assert_eq!(q.fill(&mut &b"ABCD"[..]).unwrap(), 4);
        assert_eq!(q.data(), (&b"ABC"[..], &b"D"[..]));
        let mut input = &b"EFGHI"[..];
        assert_eq!(q.fill(&mut input).unwrap(), 4);
        assert_eq!(q.fill(&mut input).unwrap(), 0);
        assert_eq!(input, b"I");
        assert!(!q.consume(9));
        assert_eq!(q.data(), (&b"ABC"[..], &b"DEFGH"[..]));
    }

    #[test]
    fn failure_keeps_unpublished_bytes_hidden() {
        struct Fail;
        impl Read for Fail {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                out[0] = 99;
                Err(io::ErrorKind::Interrupted.into())
            }
        }
        let mut q = Ring::new(3);
        q.fill(&mut &b"a"[..]).unwrap();
        assert!(q.fill(&mut Fail).is_err());
        assert_eq!(q.data(), (&b"a"[..], &[][..]));
    }

    #[test]
    fn queue_oracle() {
        // Enumerate all length-eight histories over five actions for each capacity.
        for c in 1..=5 {
            for mut code in 0..5_u32.pow(8) {
                let mut q = Ring::new(c);
                let mut expected = VecDeque::new();
                for step in 0..8 {
                    let action = (code % 5) as usize;
                    code /= 5;
                    if action < 3 {
                        let bytes: [u8; 6] = std::array::from_fn(|i| step * 6 + i as u8);
                        let offered = [1, 2, 6][action];
                        let n = offered.min(c - expected.len());
                        assert_eq!(q.fill(&mut &bytes[..offered]).unwrap(), n);
                        expected.extend(&bytes[..n]);
                    } else {
                        let n = action - 2;
                        let valid = n <= expected.len();
                        assert_eq!(q.consume(n), valid);
                        if valid {
                            expected.drain(..n);
                        }
                    }
                    let (a, b) = q.data();
                    assert!(a.iter().chain(b).eq(expected.iter()));
                }
            }
        }
    }
}
