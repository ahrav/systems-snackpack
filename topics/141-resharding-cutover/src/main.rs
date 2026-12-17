//! Batch protocol for independent oracle comparison: one event list per line.
use resharding_cutover::Migration;
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let mut migration = Migration::default();
        for token in line?.split_whitespace() {
            let result = migration.event(token.parse().expect("event byte"));
            write!(out, "{result},")?;
        }
        write!(out, "|")?;
        for field in migration.view() {
            write!(out, "{field},")?;
        }
        writeln!(out)?;
    }
    Ok(())
}
