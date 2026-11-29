//! A file-backed integer inner join. Run with `cargo run --release -p topic123-hash-join-skew`.
//! Each build occurrence owns its emitted pairs. The capacity counts retained build rows.
use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::PathBuf;
use std::time::Instant;

type Row = (u32, u32); // key and original row number

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> io::Result<Self> {
        for nonce in 0.. {
            let path = env::temp_dir().join(format!("join123-{}-{nonce}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("scratch cleanup failed: {e}");
        }
    }
}

#[derive(Debug)]
struct Part {
    path: PathBuf,
    rows: usize,
}
fn write_row(out: &mut impl Write, (key, id): Row) -> io::Result<()> {
    out.write_all(&key.to_le_bytes())?;
    out.write_all(&id.to_le_bytes())
}
fn read_row(input: &mut impl Read) -> io::Result<Row> {
    let mut buf = [0; 8];
    input.read_exact(&mut buf)?;
    Ok((
        u32::from_le_bytes(buf[..4].try_into().unwrap()),
        u32::from_le_bytes(buf[4..].try_into().unwrap()),
    ))
}
fn input(path: PathBuf, keys: &[u32]) -> io::Result<Part> {
    let mut out = BufWriter::new(File::create(&path)?);
    for (id, &key) in keys.iter().enumerate() {
        write_row(&mut out, (key, u32::try_from(id).unwrap()))?;
    }
    out.flush()?;
    Ok(Part {
        path,
        rows: keys.len(),
    })
}
fn split(part: &Part, bit: u32) -> io::Result<[Part; 2]> {
    let mut children = [0, 1].map(|digit| Part {
        path: part.path.with_file_name(format!(
            "{}-{digit}",
            part.path.file_name().unwrap().to_string_lossy()
        )),
        rows: 0,
    });
    let writer = |p: &Part| File::create(&p.path).map(BufWriter::new);
    let mut writers = [writer(&children[0])?, writer(&children[1])?];
    let mut reader = BufReader::new(File::open(&part.path)?);
    for _ in 0..part.rows {
        let row = read_row(&mut reader)?;
        let digit = ((row.0 >> bit) & 1) as usize;
        write_row(&mut writers[digit], row)?;
        children[digit].rows += 1;
    }
    for out in &mut writers {
        out.flush()?;
    }
    Ok(children)
}

#[derive(Default, Debug)]
struct Stats {
    rewritten: usize,
    probe_visits: usize,
    stalls: usize,
    peak_rows: usize,
}

struct Join<F> {
    cap: usize,
    adaptive: bool,
    stats: Stats,
    emit: F,
}
impl<F: FnMut(u32, u32)> Join<F> {
    fn chunks(&mut self, build: &Part, probe: &Part, swapped: bool) -> io::Result<()> {
        let mut reader = BufReader::new(File::open(&build.path)?);
        for start in (0..build.rows).step_by(self.cap) {
            let rows = self.cap.min(build.rows - start);
            self.stats.peak_rows = self.stats.peak_rows.max(rows);
            let mut table: HashMap<u32, Vec<u32>> = HashMap::new();
            for _ in 0..rows {
                let (key, id) = read_row(&mut reader)?;
                table.entry(key).or_default().push(id);
            }
            let mut right = BufReader::new(File::open(&probe.path)?);
            for _ in 0..probe.rows {
                let (key, id) = read_row(&mut right)?;
                if let Some(matches) = table.get(&key) {
                    for &other in matches {
                        if swapped {
                            (self.emit)(id, other);
                        } else {
                            (self.emit)(other, id);
                        }
                    }
                }
            }
            self.stats.probe_visits += probe.rows;
        }
        Ok(())
    }
    fn run(&mut self, left: &Part, right: &Part, bit: u32, stalled: bool) -> io::Result<()> {
        if left.rows == 0 || right.rows == 0 {
            return Ok(());
        }
        if left.rows <= self.cap {
            return self.chunks(left, right, false);
        }
        if self.adaptive && right.rows <= self.cap {
            return self.chunks(right, left, true);
        }
        if bit == 8 || stalled || (!self.adaptive && bit > 0) {
            return self.chunks(left, right, false);
        }
        let ls = split(left, bit)?;
        let rs = split(right, bit)?;
        self.stats.rewritten += left.rows + right.rows;
        for (l, r) in ls.iter().zip(&rs) {
            let same = l.rows == left.rows;
            self.stats.stalls += usize::from(same && r.rows > 0);
            self.run(l, r, bit + 1, same)?;
        }
        Ok(())
    }
}

fn workload(name: &str) -> (Vec<u32>, Vec<u32>, usize) {
    match name {
        "example" => (vec![7, 7, 7, 7, 7, 7, 2, 4], vec![7, 7, 2, 8], 3),
        "uniform" => ((0..32768).collect(), (0..32768).collect(), 256),
        "one-sided" => (
            vec![7; 32768],
            (0..32768).map(|i| if i < 2 { 7 } else { 2 * i }).collect(),
            256,
        ),
        "two-sided" => (vec![7; 4096], vec![7; 256], 64),
        _ => panic!("expected example, uniform, one-sided or two-sided"),
    }
}
fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let (left, right, cap) = workload(args.first().map_or("example", String::as_str));
    let adaptive = match args.get(1).map_or("adaptive", String::as_str) {
        "adaptive" => true,
        "chunk" => false,
        _ => panic!("expected adaptive or chunk"),
    };
    let dir = Scratch::new()?;
    let l = input(dir.0.join("left"), &left)?;
    let r = input(dir.0.join("right"), &right)?;
    let mut count = 0u64;
    let mut checksum = 0u64;
    let start = Instant::now();
    let mut join = Join {
        cap,
        adaptive,
        stats: Stats::default(),
        emit: |i, j| {
            count += 1;
            checksum = checksum.wrapping_add((u64::from(i) << 32) | u64::from(j));
        },
    };
    join.run(&l, &r, 0, false)?;
    println!(
        "ns={} pairs={count} checksum={checksum} rewritten={} probe_visits={} stalls={} peak_rows={}",
        start.elapsed().as_nanos(),
        join.stats.rewritten,
        join.stats.probe_visits,
        join.stats.stalls,
        join.stats.peak_rows
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_pair_identities() -> io::Result<()> {
        let dir = Scratch::new()?;
        let mut cases = vec![
            vec![],
            vec![0],
            vec![1, 1, 1, 1],
            vec![0, 2, 4, 6],
            vec![1, 2, 3, 0],
            vec![1, 2, 0, 1, 1, 3],
        ];
        for bits in 0..8 {
            cases.push((0..3).map(|i| (bits >> i) & 1).collect());
        }
        for a in &cases {
            for b in &cases {
                let left = input(dir.0.join("a"), a)?;
                let right = input(dir.0.join("b"), b)?;
                let mut expected = vec![];
                for (i, x) in a.iter().enumerate() {
                    for (j, y) in b.iter().enumerate() {
                        if x == y {
                            expected.push((i as u32, j as u32));
                        }
                    }
                }
                for cap in [1, 2, 3, 4] {
                    for adaptive in [false, true] {
                        let mut got = vec![];
                        let mut join = Join {
                            cap,
                            adaptive,
                            stats: Stats::default(),
                            emit: |i, j| got.push((i, j)),
                        };
                        join.run(&left, &right, 0, false)?;
                        assert!(join.stats.peak_rows <= cap);
                        got.sort_unstable();
                        assert_eq!(got, expected);
                    }
                }
            }
        }
        Ok(())
    }
    #[test]
    fn truncated_record_fails() {
        assert_eq!(
            read_row(&mut &[0; 7][..]).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
    }
}
