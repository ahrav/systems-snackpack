//! Receive one JOB on a Linux Unix socket. See `examples/verify.sh`.
//!
//! The caller collects every installed descriptor before calling [Frame::receive].
//! Only a complete frame transfers ownership. A rejected or abandoned frame drops
//! all of its handles. Use `std::os::fd::OwnedFd` in a receiver.
//!
//! ```
//! use descriptor_passing::{Frame, Outcome, Transport};
//! let frame = Frame::new(Transport::Stream);
//! let Outcome::Pending(frame) = frame.receive(b"J", vec!["a","b","c"], false, false)
//!     else { panic!("expected a prefix") };
//! assert!(matches!(frame.receive(b"OB", vec![], false, false),
//!                  Outcome::Job(["a","b","c"])));
//! ```

/// A packet must contain a whole tag. Stream reads stop at the frame boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Transport {
    /// One sequenced packet per job.
    Packet,
    /// Rights travel with the first byte of each three-byte frame.
    Stream,
}

/// Private state for one in-progress job. Drop it on EOF, timeout or cancellation.
#[derive(Debug)]
pub struct Frame<T> {
    transport: Transport,
    matched: usize,
    held: Vec<T>,
}

/// The caller can only use the handles after receiving a complete frame.
#[must_use]
#[derive(Debug)]
pub enum Outcome<T> {
    /// Wait for more stream bytes.
    Pending(Frame<T>),
    /// The job now owns all three handles.
    Job([T; 3]),
    /// Discard this record or abort the invalid stream.
    Rejected,
}

impl<T> Frame<T> {
    /// Start with no bytes or descriptors.
    pub fn new(transport: Transport) -> Self {
        Self {
            transport,
            matched: 0,
            held: Vec::new(),
        }
    }

    /// Consume one data fragment and all its owned handles, even on failure.
    /// The last two arguments reflect MSG_TRUNC and MSG_CTRUNC, respectively.
    /// This protocol uses only SCM_RIGHTS. The caller checks resource roles.
    pub fn receive(
        mut self,
        data: &[u8],
        rights: Vec<T>,
        truncated: bool,
        control_cut: bool,
    ) -> Outcome<T> {
        let expected = if self.matched == 0 { 3 } else { 0 };
        if truncated
            || control_cut
            || data.is_empty()
            || rights.len() != expected
            || !b"JOB"[self.matched..].starts_with(data)
        {
            return Outcome::Rejected;
        }
        if self.matched == 0 {
            self.held = rights;
        }
        self.matched += data.len();
        if self.matched == 3 {
            let Ok(job) = self.held.try_into() else {
                unreachable!("first receive requires three handles")
            };
            Outcome::Job(job)
        } else if self.transport == Transport::Stream {
            Outcome::Pending(self)
        } else {
            Outcome::Rejected
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Handle<'a>(&'a Cell<usize>);
    impl Drop for Handle<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    #[test]
    fn truncated_record_releases_the_installed_subset() {
        let closed = Cell::new(0);
        let f = Frame::new(Transport::Packet);
        assert!(matches!(
            f.receive(b"JOB", vec![Handle(&closed)], false, true),
            Outcome::Rejected
        ));
        assert_eq!(closed.get(), 1);
    }

    #[test]
    fn later_rights_reject_and_close_both_sets() {
        let closed = Cell::new(0);
        let f = Frame::new(Transport::Stream);
        let Outcome::Pending(f) = f.receive(
            b"J",
            (0..3).map(|_| Handle(&closed)).collect(),
            false,
            false,
        ) else {
            panic!()
        };
        assert_eq!(closed.get(), 0);
        assert!(matches!(
            f.receive(b"OB", vec![Handle(&closed)], false, false),
            Outcome::Rejected
        ));
        assert_eq!(closed.get(), 4);
    }

    #[test]
    fn cancellation_releases_real_descriptors() {
        use std::{io::Read, os::fd::OwnedFd, os::unix::net::UnixStream};
        let (mut reader, writer) = UnixStream::pair().unwrap();
        reader.set_nonblocking(true).unwrap();
        let handles: Vec<OwnedFd> = (0..3).map(|_| writer.try_clone().unwrap().into()).collect();
        drop(writer);
        let Outcome::Pending(f) =
            Frame::new(Transport::Stream).receive(b"JO", handles, false, false)
        else {
            panic!()
        };
        assert_eq!(
            reader.read(&mut [0]).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        drop(f);
        assert_eq!(reader.read(&mut [0]).unwrap(), 0);
    }
}
