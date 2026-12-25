//! One reactor takes jobs after acknowledging its normal, level-triggered eventfd.
//! Before blocking, finish the batch and honor [`Turn::again`].
//! Run `cargo run -p reactor-wake --example wake` for the two-job race.
//!
//! ```
//! use reactor_wake::{Inbox, Policy};
//! let inbox = Inbox::new(Policy::WhenEmpty);
//! inbox.post('A', || Ok(())).unwrap();
//! inbox.post('B', || panic!("already pending")).unwrap();
//! let turn = inbox.take(|| Ok(1), 1.try_into().unwrap()).unwrap();
//! assert_eq!(turn.jobs, ['A']);
//! assert!(turn.again);
//! ```
use std::collections::VecDeque;
use std::io::{self, ErrorKind};
use std::num::NonZeroUsize;
use std::sync::Mutex;

/// Which producer owes a write of one to the shared eventfd.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// Each submission writes once.
    EveryJob,
    /// Only the producer that found the queue empty writes.
    WhenEmpty,
}

/// A FIFO for multiple producers and one reader. All callbacks use the same
/// nonblocking eventfd. Each producer must finish its notification.
pub struct Inbox<T> {
    queue: Mutex<VecDeque<T>>,
    policy: Policy,
}

/// Work the reactor owns after one queue check.
#[derive(Debug)]
pub struct Turn<T> {
    /// Counter value for diagnostics. Zero means the read would block.
    pub count: u64,
    /// Run these jobs outside the queue lock.
    pub jobs: Vec<T>,
    /// Schedule another turn before blocking if work remained under the lock.
    pub again: bool,
}

impl<T> Inbox<T> {
    /// Start with an empty queue and a fixed notification policy.
    pub fn new(policy: Policy) -> Self {
        Self {
            queue: Mutex::new(VecDeque::new()),
            policy,
        }
    }

    /// Publish a job, then call `signal` to write one unit if required.
    /// On a hard error the job was already published. Recover the wake path
    /// before sleeping. Resubmitting the job could duplicate it.
    pub fn post(&self, job: T, mut signal: impl FnMut() -> io::Result<()>) -> io::Result<()> {
        let notify = {
            let mut q = self.queue.lock().unwrap();
            let empty = q.is_empty();
            q.push_back(job);
            empty || self.policy == Policy::EveryJob
        };
        if notify {
            // A full counter was already readable. Its sole reader checks the queue next.
            nonblocking(&mut signal)?;
        }
        Ok(())
    }

    /// Read the normal counter once, then take up to `budget` jobs in FIFO order.
    /// Call on readiness and on each local continuation. A hard read error
    /// requires recovery before the reactor can block again.
    pub fn take(
        &self,
        mut read: impl FnMut() -> io::Result<u64>,
        budget: NonZeroUsize,
    ) -> io::Result<Turn<T>> {
        let count = nonblocking(&mut read)?.unwrap_or(0);
        let mut q = self.queue.lock().unwrap();
        let limit = budget.get().min(q.len());
        let jobs = q.drain(..limit).collect();
        Ok(Turn {
            count,
            jobs,
            again: !q.is_empty(),
        })
    }
}

fn nonblocking<T>(op: &mut impl FnMut() -> io::Result<T>) -> io::Result<Option<T>> {
    loop {
        match op() {
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(None),
            result => return result.map(Some),
        }
    }
}

#[cfg(test)]
mod tests;
