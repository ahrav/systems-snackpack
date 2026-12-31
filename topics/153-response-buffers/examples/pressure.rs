//! Each tick offers A chunks and optionally one B chunk. B drains every tick.
use response_buffers::{
    Pool,
    Stream::{A, B},
};

fn simulate(
    limit: usize,
    offers: usize,
    drain_every: usize,
    positions: &[usize],
) -> (usize, usize) {
    let p = Pool::<16384>::new(limit);
    let mut waiting = Vec::new();
    let (mut done_a, mut done_b) = (0, 0);
    for (tick, &pos) in positions.iter().enumerate() {
        let mut status = None;
        for i in 0..=offers {
            if i == pos {
                status = p.build(B, |dst| dst[0] = 2);
            }
            if i < offers
                && let Some(chunk) = p.build(A, |dst| dst[0] = 1)
            {
                waiting.push(chunk);
            }
        }
        assert!(p.held() <= 3 * 16384);
        done_b += usize::from(status.is_some());
        if (tick + 1).is_multiple_of(drain_every) {
            done_a += waiting.len();
            waiting.clear();
        }
    }
    p.reset(A);
    drop(waiting);
    assert_eq!(p.held(), 0);
    (done_a, done_b)
}

fn main() {
    for (name, a, drain, pos, expected) in [
        ("stalled", 3, 1001, 3, [(0, 1000), (0, 0)]),
        ("solo", 3, 1, 4, [(2000, 0), (3000, 0)]),
        ("mixed", 2, 1, 2, [(2000, 1000), (2000, 1000)]),
    ] {
        for limit in [2, 3] {
            let counts = simulate(limit, a, drain, &[pos; 1000]);
            assert_eq!(counts, expected[limit - 2]);
            println!("{name} cap={limit} completed {counts:?}");
        }
    }
    // Replay each order for both policies. The fourth tick drains all of A.
    for seed in 1..=9u64 {
        let mut state = seed;
        let order: [usize; 1000] = std::array::from_fn(|_| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            (state >> 62) as usize
        });
        let capped = simulate(2, 3, 4, &order);
        let shared = simulate(3, 3, 4, &order);
        // B can win the first slot race each cycle. If so, it can win again
        // by arriving first, until a third A locks out B for the rest of the cycle.
        let hits = order
            .chunks_exact(4)
            .map(|c| {
                if c[0] == 3 {
                    0
                } else {
                    1 + c[1..].iter().take_while(|&&i| i == 0).count()
                }
            })
            .sum();
        assert_eq!(capped, (500, 1000));
        let short = order
            .chunks_exact(4)
            .filter(|c| c[0] != 3 && c[1..] == [0, 0, 0])
            .count();
        assert_eq!(shared, (750 - short, hits));
        println!("intermittent seed={seed} cap=2 {capped:?} cap=3 {shared:?}");
    }
}
