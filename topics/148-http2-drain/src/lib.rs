//! Model one HTTP/2 server draining requests on one connection.
//! Reserve each request before the handler can run. Keep that reservation
//! through completion. Run `cargo run -p http2-drain --example orders`.
//!
//! ```
//! use http2_drain::{Client, Server, NOTICE, Outcome};
//! let (mut pool, mut server) = (Client::default(), Server::default());
//! pool.receive(NOTICE);
//! assert!(!pool.can_open());
//! assert!(server.reserve(5)); // Already in transit.
//! pool.receive(server.freeze());
//! assert_eq!(pool.at_close(5, false), Outcome::Unknown);
//! assert_eq!(pool.at_close(7, false), Outcome::Unprocessed);
//! ```

/// Largest possible stream ID. A graceful first GOAWAY carries this value.
pub const NOTICE: u32 = (1 << 31) - 1;

fn check_request(id: u32) {
    assert!(id <= NOTICE && id % 2 == 1, "expected a client stream");
}

/// The connection owner serializes reservations with the final GOAWAY.
#[derive(Default)]
pub struct Server {
    highest: u32,
    frozen: bool,
}

impl Server {
    /// Reserve a distinct decoded request once, just before application handoff.
    /// A false result forbids handoff. The protocol layer still handles framing.
    ///
    /// # Panics
    /// Panics unless the ID is an odd 31-bit integer.
    #[must_use]
    pub fn reserve(&mut self, id: u32) -> bool {
        check_request(id);
        if self.frozen {
            return false;
        }
        self.highest = self.highest.max(id);
        true
    }

    /// Stop new handoffs and return the final inclusive limit. Already
    /// reserved work can still finish. Call after the chosen grace interval.
    pub fn freeze(&mut self) -> u32 {
        self.frozen = true;
        self.highest
    }
}

/// Evidence for one request when the transport closes.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The client received the full response, including the end of the stream.
    Complete,
    /// GOAWAY rules out application processing on this connection.
    Unprocessed,
    /// Check application state or require idempotence before replay.
    Unknown,
}

/// The client tracks only delivered notices from a conforming HTTP/2 server.
#[derive(Default)]
pub struct Client {
    last: Option<u32>,
}

impl Client {
    /// Apply a GOAWAY from this connection.
    ///
    /// # Panics
    /// Panics on an increasing limit, an even nonzero ID or an ID above 31 bits.
    pub fn receive(&mut self, last: u32) {
        if last != 0 {
            check_request(last);
        }
        assert!(last <= self.last.unwrap_or(NOTICE), "limit increased");
        self.last = Some(last);
    }

    /// Whether GOAWAY still allows new streams on this live connection.
    pub fn can_open(&self) -> bool {
        self.last.is_none()
    }

    /// Classify an already sent request, given only response completion and
    /// GOAWAY. Handle explicit stream refusals separately.
    ///
    /// # Panics
    /// Panics on invalid request IDs or a response above a promised limit.
    pub fn at_close(&self, id: u32, complete: bool) -> Outcome {
        check_request(id);
        if id > self.last.unwrap_or(NOTICE) {
            assert!(!complete, "response contradicts GOAWAY");
            Outcome::Unprocessed
        } else if complete {
            Outcome::Complete
        } else {
            Outcome::Unknown
        }
    }
}

#[cfg(test)]
mod tests;
