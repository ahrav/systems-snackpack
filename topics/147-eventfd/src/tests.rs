use super::*;
use std::cell::Cell;

fn budget(n: usize) -> NonZeroUsize {
    NonZeroUsize::new(n).unwrap()
}

#[test]
fn every_delivery_matches_the_submission_ledger() {
    // Each of four turns has three independent arrival slots. The oracle
    // tracks only submitted IDs and an index, independent of wake counts.
    let mut traces = 0;
    for policy in [Policy::EveryJob, Policy::WhenEmpty] {
        for cap in 1..=3 {
            for mask in 0..4096 {
                let inbox = Inbox::new(policy);
                let counter = Cell::new(0_u64);
                let read = || match counter.replace(0) {
                    0 => Err(ErrorKind::WouldBlock.into()),
                    n => Ok(n),
                };
                let mut ledger = Vec::new();
                let mut delivered = 0;
                let arrive = |slot: usize, ledger: &mut Vec<usize>| {
                    if mask & (1 << slot) != 0 {
                        ledger.push(slot);
                        inbox
                            .post(slot, || {
                                counter.set(counter.get() + 1);
                                Ok(())
                            })
                            .unwrap();
                    }
                };
                let mut again = false;
                for step in 0..4 {
                    arrive(3 * step, &mut ledger);
                    let turn = inbox
                        .take(
                            || {
                                let value = read();
                                arrive(3 * step + 1, &mut ledger);
                                value
                            },
                            budget(cap),
                        )
                        .unwrap();
                    let end = (delivered + cap).min(ledger.len());
                    assert_eq!(turn.jobs, ledger[delivered..end]);
                    delivered = end;
                    again = turn.again;
                    assert_eq!(again, delivered < ledger.len());
                    arrive(3 * step + 2, &mut ledger);
                    assert!(delivered == ledger.len() || again || counter.get() > 0);
                }
                // There are at most twelve jobs and one spare notification.
                for _ in 0..13 {
                    if !again && counter.get() == 0 {
                        break;
                    }
                    let turn = inbox.take(read, budget(cap)).unwrap();
                    let end = (delivered + cap).min(ledger.len());
                    assert_eq!(turn.jobs, ledger[delivered..end]);
                    delivered = end;
                    again = turn.again;
                }
                assert_eq!(delivered, ledger.len());
                assert!(!again && counter.get() == 0);
                traces += 1;
            }
        }
    }
    assert_eq!(traces, 24576);
    println!("ledger traces={traces}");
}

#[test]
fn budget_keeps_remaining_work_runnable() {
    for (policy, writes) in [(Policy::EveryJob, 100), (Policy::WhenEmpty, 1)] {
        let inbox = Inbox::new(policy);
        let mut signals = 0;
        for job in 0..100 {
            inbox
                .post(job, || {
                    signals += 1;
                    Ok(())
                })
                .unwrap();
        }
        assert_eq!(signals, writes);
        let first = inbox.take(|| Ok(signals), budget(64)).unwrap();
        assert!(first.again);
        assert_eq!(first.jobs, (0..64).collect::<Vec<_>>());
        let last = inbox
            .take(|| Err(ErrorKind::WouldBlock.into()), budget(64))
            .unwrap();
        assert_eq!(last.count, 0);
        assert_eq!(last.jobs, (64..100).collect::<Vec<_>>());
        assert!(!last.again);
    }
}

#[test]
fn publication_precedes_even_a_delayed_signal() {
    let inbox = Inbox::new(Policy::WhenEmpty);
    inbox
        .post('A', || {
            inbox.post('B', || panic!("the first producer owes the wake"))?;
            let turn = inbox.take(|| Err(ErrorKind::WouldBlock.into()), budget(2))?;
            assert_eq!(turn.jobs, ['A', 'B']);
            Ok(())
        })
        .unwrap();
    assert!(inbox.take(|| Ok(1), budget(2)).unwrap().jobs.is_empty());
}

#[test]
fn interrupted_io_retries_without_reposting() {
    let inbox = Inbox::new(Policy::EveryJob);
    let mut writes = [Err(ErrorKind::Interrupted.into()), Ok(())].into_iter();
    inbox.post(7, || writes.next().unwrap()).unwrap();
    let mut reads = [Err(ErrorKind::Interrupted.into()), Ok(1)].into_iter();
    let turn = inbox.take(|| reads.next().unwrap(), budget(2)).unwrap();
    assert_eq!(turn.jobs, [7]);
    assert_eq!(turn.count, 1);
    assert!(reads.next().is_none() && writes.next().is_none());
}

#[test]
fn hard_errors_surface_and_preserve_work() {
    let inbox = Inbox::new(Policy::WhenEmpty);
    let fault = ErrorKind::BrokenPipe;
    assert_eq!(
        inbox.post(42, || Err(fault.into())).unwrap_err().kind(),
        fault
    );
    assert_eq!(
        inbox
            .take(|| Err(fault.into()), budget(1))
            .unwrap_err()
            .kind(),
        fault
    );
    let recovered = inbox
        .take(|| Err(ErrorKind::WouldBlock.into()), budget(1))
        .unwrap();
    assert_eq!(recovered.jobs, [42]);
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn kernel_counter_and_second_producer() {
    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::fd::FromRawFd;

    unsafe extern "C" {
        fn eventfd(initval: u32, flags: i32) -> i32;
    }
    // Linux UAPI values on x86-64 and AArch64.
    const NONBLOCK: i32 = 0o4000;
    const CLOEXEC: i32 = 0o2000000;
    // SAFETY: eventfd takes only integers. A successful call yields a fresh fd.
    let fd = unsafe { eventfd(0, NONBLOCK | CLOEXEC) };
    assert!(fd >= 0, "{}", io::Error::last_os_error());
    // SAFETY: File takes sole ownership of this valid descriptor.
    let file = unsafe { File::from_raw_fd(fd) };
    let signal = || (&file).write_all(&1_u64.to_ne_bytes());
    let read = || {
        let mut bytes = [0; 8];
        (&file).read_exact(&mut bytes)?;
        Ok(u64::from_ne_bytes(bytes))
    };
    let inbox = Inbox::new(Policy::EveryJob);
    inbox.post('A', signal).unwrap();
    let first = inbox
        .take(
            || {
                let value = read()?;
                std::thread::scope(|s| s.spawn(|| inbox.post('B', signal)).join().unwrap())?;
                Ok(value)
            },
            budget(2),
        )
        .unwrap();
    assert_eq!(first.count, 1);
    assert_eq!(first.jobs, ['A', 'B']);
    let spare = inbox.take(read, budget(2)).unwrap();
    assert_eq!(spare.count, 1);
    assert!(spare.jobs.is_empty());

    (&file).write_all(&(u64::MAX - 1).to_ne_bytes()).unwrap();
    assert_eq!(signal().unwrap_err().kind(), ErrorKind::WouldBlock);
    inbox.post('C', signal).unwrap();
    let full = inbox.take(read, budget(2)).unwrap();
    assert_eq!(full.count, u64::MAX - 1);
    assert_eq!(full.jobs, ['C']);
    assert_eq!(read().unwrap_err().kind(), ErrorKind::WouldBlock);
    println!("kernel read=1 jobs=AB spare=1 full={} jobs=C", full.count);
}
