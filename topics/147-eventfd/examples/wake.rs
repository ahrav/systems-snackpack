//! Force B to arrive after the read and before the reactor locks the queue.
use reactor_wake::{Inbox, Policy};
use std::cell::Cell;
use std::io::{self, ErrorKind};

fn main() -> io::Result<()> {
    let inbox = Inbox::new(Policy::EveryJob);
    let counter = Cell::new(0_u64);
    let signal = || {
        counter.set(counter.get() + 1);
        Ok(())
    };
    let read = || match counter.replace(0) {
        0 => Err(ErrorKind::WouldBlock.into()),
        n => Ok(n),
    };
    inbox.post('A', signal)?;
    let budget = 2.try_into().unwrap();
    let batch = inbox.take(
        || {
            let n = read()?;
            inbox.post('B', signal)?;
            Ok(n)
        },
        budget,
    )?;
    println!("read={} jobs={:?}", batch.count, batch.jobs);
    let spare = inbox.take(read, budget)?;
    println!("read={} jobs={:?}", spare.count, spare.jobs);
    Ok(())
}
