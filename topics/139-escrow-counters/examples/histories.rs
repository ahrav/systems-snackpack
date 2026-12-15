//! Streams every six-step history for comparison with the per-unit Python oracle.
use std::io::{self, BufWriter, Write};
use topic139_escrow_counters::{Owner, Replica};

fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    for history in 0..8_u32.pow(6) {
        let mut replicas = [
            Replica::new(Owner::A, [2, 1]),
            Replica::new(Owner::B, [2, 1]),
        ];
        let mut messages = [replicas[0].snapshot(), replicas[1].snapshot()];
        let mut accepted = 0_u8;
        for step in 0..6 {
            let op = ((history >> (3 * step)) & 7) as usize;
            let i = op % 2;
            let ok = match op {
                0 | 1 => replicas[i].spend(1).unwrap(),
                2 | 3 => replicas[i].transfer(1).unwrap(),
                4 | 5 => {
                    messages[i] = replicas[i].snapshot();
                    true
                }
                6 | 7 => {
                    replicas[1 - i].merge(&messages[i]).unwrap();
                    true
                }
                _ => unreachable!(),
            };
            accepted |= u8::from(ok) << step;
            let mut global = replicas[0].snapshot();
            global.merge(&replicas[1].snapshot()).unwrap();
            let usable = replicas[0].rights() + replicas[1].rights();
            assert!(usable <= global.stock());
        }
        let mut global = replicas[0].snapshot();
        global.merge(&replicas[1].snapshot()).unwrap();
        writeln!(
            out,
            "{} {} {} {}",
            accepted,
            replicas[0].rights(),
            replicas[1].rights(),
            global.stock()
        )?;
    }
    Ok(())
}
