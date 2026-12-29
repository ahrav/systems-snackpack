//! Check every length-seven history against an independent disk and action log.
use watch_overflow::Cache;

// 0 and 1 toggle names in different directories. 2 loses a delete or create,
// 3 loses coverage, 4 starts a scan, 5 finishes it and 6 reports a scan error.
const RADIX: usize = 7;
const DEPTH: u32 = 7;

fn check(mut code: usize) {
    let mut disk = 1_u8;
    let mut cache = Cache::default();
    let initial = cache.begin();
    assert!(cache.finish(initial, Some(disk)));
    let mut worker = None;
    let mut log = [0; DEPTH as usize];
    for i in 0..log.len() {
        let action = code % RADIX;
        code /= RADIX;
        log[i] = action;
        match action {
            0..=2 => {
                disk ^= if action == 1 { 2 } else { 1 };
                cache.invalidate();
            }
            3 => cache.invalidate(),
            4 => worker = Some((cache.begin(), disk)),
            _ => {
                if let Some((scan, names)) = worker.take() {
                    cache.finish(scan, (action == 5).then_some(names));
                }
            }
        }
        // Derive eligibility from the prefix alone. A completion consumes
        // the worker. Further completions have no effect until a new start.
        let prefix = &log[..=i];
        let eligible = match prefix.iter().rposition(|&x| x <= 4) {
            None => true,
            Some(j) => prefix[j] == 4 && prefix.get(j + 1) == Some(&5),
        };
        assert_eq!(
            cache.read().copied(),
            eligible.then_some(disk),
            "{prefix:?}"
        );
    }
    let quiet = cache.begin();
    assert!(cache.finish(quiet, Some(disk)));
    assert_eq!(cache.read(), Some(&disk));
}

fn main() {
    let count = RADIX.pow(DEPTH);
    for code in 0..count {
        check(code);
    }
    println!(
        "{count} histories, {} prefix checks, {count} quiet rebuilds",
        count * DEPTH as usize
    );
}
