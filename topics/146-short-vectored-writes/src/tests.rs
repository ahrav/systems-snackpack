use super::*;
use std::io::Read;
use std::os::unix::net::UnixStream;
use std::time::Duration;

const FRAME: &[u8] = b"4:RUST,";

fn remaining(slices: &[IoSlice<'_>]) -> Vec<u8> {
    slices.iter().flat_map(|s| s.iter().copied()).collect()
}

struct Fault(ErrorKind);

impl Write for Fault {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        assert!(!buf.is_empty());
        Err(self.0.into())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn all_layouts_and_successful_write_boundaries() {
    let mut runs = 0;
    // Three cuts allow empty slices. Each bit marks a stop after one byte.
    for a in 0..=7 {
        for b in a..=7 {
            for c in b..=7 {
                for mask in 0..64 {
                    let mut parts =
                        [&FRAME[..a], &FRAME[a..b], &FRAME[b..c], &FRAME[c..]].map(IoSlice::new);
                    let mut pending = &mut parts[..];
                    let mut got = [0; 7];
                    let mut start = 0;
                    for end in 1..=7 {
                        if end < 7 && mask & (1 << (end - 1)) == 0 {
                            continue;
                        }
                        for kind in [ErrorKind::Interrupted, ErrorKind::WouldBlock] {
                            let err = step(&mut Fault(kind), &mut pending).unwrap_err();
                            assert_eq!(err.kind(), kind);
                            assert_eq!(remaining(pending), &FRAME[start..]);
                        }
                        // The destination itself enforces the prefix length.
                        let n = step(&mut &mut got[start..end], &mut pending).unwrap();
                        assert_eq!(n, end - start);
                        assert_eq!(&got[..end], &FRAME[..end]);
                        assert_eq!(remaining(pending), &FRAME[end..]);
                        start = end;
                    }
                    assert!(pending.is_empty());
                    runs += 1;
                }
            }
        }
    }
    assert_eq!(runs, 7680);
    println!("layouts=120 schedules=64 traces={runs}");
}

#[test]
fn exhausted_or_stalled_or_broken() {
    let mut parts = [IoSlice::new(FRAME)];
    let mut pending = &mut parts[..];
    step(&mut &mut [0; 5][..], &mut pending).unwrap();
    let err = step(&mut &mut [][..], &mut pending).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::WriteZero);
    assert_eq!(remaining(pending), b"T,");
    let err = step(&mut Fault(ErrorKind::BrokenPipe), &mut pending).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::BrokenPipe);
    assert_eq!(remaining(pending), b"T,");
    let mut empty = [IoSlice::new(b""); 20];
    assert_eq!(
        step(&mut Fault(ErrorKind::BrokenPipe), &mut &mut empty[..]).unwrap(),
        0
    );
}

#[test]
fn batch_boundary() {
    let mut parts = [IoSlice::new(b"x"); 33];
    let mut pending = &mut parts[..];
    let mut dst = Vec::new();
    for n in [16, 16, 1, 0] {
        assert_eq!(step(&mut dst, &mut pending).unwrap(), n);
    }
    assert_eq!(dst, [b'x'; 33]);
}

#[test]
fn pause_reader_until_sender_blocks() -> io::Result<()> {
    let (mut tx, mut rx) = UnixStream::pair()?;
    tx.set_nonblocking(true)?;
    rx.set_read_timeout(Some(Duration::from_secs(5)))?;
    let payload: Vec<u8> = (0..4 * 1024 * 1024).map(|i| (i % 251) as u8).collect();
    let header = format!("{}:", payload.len());
    let mut parts = [
        IoSlice::new(header.as_bytes()),
        IoSlice::new(&payload),
        IoSlice::new(b","),
    ];
    let mut pending = &mut parts[..];
    let expected = [header.as_bytes(), &payload, b","].concat();
    let mut got = vec![0; expected.len()];
    let (mut accepted, mut read, mut blocks, mut shorts) = (0, 0, 0, 0);
    while !pending.is_empty() {
        match step(&mut tx, &mut pending) {
            Ok(n) => {
                assert!(n > 0);
                accepted += n;
                shorts += usize::from(accepted < expected.len());
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                assert!(read < accepted, "sender stalled with nothing to drain");
                rx.read_exact(&mut got[read..accepted])?;
                read = accepted;
                blocks += 1;
            }
            Err(e) => return Err(e),
        }
    }
    drop(tx);
    rx.read_exact(&mut got[read..])?;
    assert_eq!(rx.read(&mut [0])?, 0);
    assert_eq!(accepted, expected.len());
    assert!(got == expected);
    println!("bytes={accepted} short={shorts} blocked={blocks} exact=true");
    Ok(())
}

#[test]
fn out_of_batch_count_cannot_discard_the_tail() {
    struct Overreport;
    impl Write for Overreport {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Ok(17)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut parts = [IoSlice::new(b"x"); 17];
    let mut pending = &mut parts[..];
    let err = step(&mut Overreport, &mut pending).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert_eq!(remaining(pending), [b'x'; 17]);
}
