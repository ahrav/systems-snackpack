//! Force a short write after the first three payload bytes.

use std::io::{self, IoSlice, Write};

fn main() -> io::Result<()> {
    let mut parts = [
        IoSlice::new(b"4:"),
        IoSlice::new(b"RUST"),
        IoSlice::new(b","),
    ];
    let mut pending = &mut parts[..];
    let mut dst = [0; 7];
    for chunk in dst.chunks_mut(5) {
        let n = (&mut *chunk).write_vectored(pending)?;
        IoSlice::advance_slices(&mut pending, n);
        let left = pending.iter().map(|p| p.len()).sum::<usize>();
        println!("accepted={n} left={left}");
    }
    assert!(pending.is_empty());
    assert_eq!(&dst, b"4:RUST,");
    Ok(())
}
