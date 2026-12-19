//! Read one saved return address from a bounded stack snapshot.
//! Both the rule and the entire word must fit. Run with `cargo test -p stack-unwinding`.
//! This models a single 64-bit little-endian CFI row, without parsing DWARF.

/// Resolve a stack-relative canonical frame address and read its saved return PC.
/// The first byte of the snapshot has virtual address `sp`.
/// A missing byte or an unrepresentable address stops the walk.
///
/// ```
/// use stack_unwinding::return_pc;
/// let mut data = [0; 48];
/// data[40..].copy_from_slice(&123_u64.to_le_bytes());
/// assert_eq!(return_pc(&data, 0x1000, 48, -8), Some(123));
/// assert_eq!(return_pc(&data[..32], 0x1000, 48, -8), None);
/// ```
pub fn return_pc(data: &[u8], sp: u64, cfa_delta: i64, slot_delta: i64) -> Option<u64> {
    let cfa = sp.checked_add_signed(cfa_delta)?;
    let slot = cfa.checked_add_signed(slot_delta)?;
    slot.checked_add(7)?;
    let offset = usize::try_from(slot.checked_sub(sp)?).ok()?;
    let word = data.get(offset..)?.first_chunk::<8>()?;
    Some(u64::from_le_bytes(*word))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The oracle uses wide arithmetic and fetches bytes by virtual address.
    #[test]
    fn compare_virtual_memory() {
        let data: Vec<u8> = (1..=64).collect();
        let range = 0..=i128::from(u64::MAX);
        let mut tested = 0;
        for sp in [0, 0x1000, u64::MAX - 31, u64::MAX] {
            for len in 0..=64 {
                for delta in -8..=72 {
                    for rel in [-16, -8, -1, 0, 7] {
                        let cfa = i128::from(sp) + i128::from(delta);
                        let start = cfa + i128::from(rel);
                        let memory = (i128::from(sp)..).zip(&data[..len]);
                        let mut expected = Some(0_u64).filter(|_| range.contains(&cfa));
                        for byte in (start..start + 8).rev() {
                            let value = memory
                                .clone()
                                .find(|(a, _)| *a == byte && range.contains(a));
                            expected = expected
                                .zip(value)
                                .map(|(n, (_, b))| n * 256 + u64::from(*b));
                        }
                        assert_eq!(return_pc(&data[..len], sp, delta, rel), expected);
                        tested += 1;
                    }
                }
            }
        }
        assert_eq!(tested, 105_300);
    }

    #[test]
    fn refuses_intermediate_wrap() {
        assert_eq!(return_pc(&[0; 16], 3, -4, 4), None);
        assert_eq!(return_pc(&[0; 16], u64::MAX - 7, 8, -8), None);
    }
}
