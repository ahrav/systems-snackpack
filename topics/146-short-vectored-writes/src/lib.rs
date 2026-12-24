//! Resume one ordered byte stream after a partial vectored write.
//!
//! The accepted prefix followed by the pending slices equals the original frame.
//! Run `cargo run -p short-vectored-writes --example short` for a split inside a payload.

use std::io::{self, ErrorKind, IoSlice, Write};

/// Attempt one write and keep the exact suffix in `pending`.
///
/// Keep one writer and the backing bytes alive through all retries. A positive
/// result counts accepted bytes. Zero means the queue was empty. Retry
/// `Interrupted` immediately and `WouldBlock` after writable readiness.
/// Stop on other errors. Earlier calls may have accepted part of this frame.
///
/// This example offers at most 16 descriptors per call. The caller must also
/// keep the total offered length within the writer's byte limit.
///
/// ```
/// use short_vectored_writes::step;
/// use std::io::IoSlice;
/// let mut frame = [IoSlice::new(b"4:"), IoSlice::new(b"RUST"), IoSlice::new(b",")];
/// let mut pending = &mut frame[..];
/// let mut first = [0; 5];
/// assert_eq!(step(&mut &mut first[..], &mut pending).unwrap(), 5);
/// assert_eq!(&first, b"4:RUS");
/// assert_eq!(&*pending[0], b"T");
/// ```
pub fn step<W: Write>(writer: &mut W, pending: &mut &mut [IoSlice<'_>]) -> io::Result<usize> {
    IoSlice::advance_slices(pending, 0);
    if pending.is_empty() {
        return Ok(0);
    }
    let batch = &pending[..pending.len().min(16)];
    let n = writer.write_vectored(batch)?;
    if n == 0 {
        return Err(ErrorKind::WriteZero.into());
    }
    if n > batch.iter().map(|slice| slice.len()).sum::<usize>() {
        return Err(ErrorKind::InvalidData.into());
    }
    IoSlice::advance_slices(pending, n);
    Ok(n)
}

#[cfg(test)]
mod tests;
