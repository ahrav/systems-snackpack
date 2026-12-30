//! Enumerate all reads for a short job. The oracle lists legal cuts explicitly.
use descriptor_passing::{Frame, Outcome, Transport};
use std::cell::Cell;

struct Token<'a>(&'a Cell<bool>);
impl Drop for Token<'_> {
    fn drop(&mut self) {
        assert!(!self.0.replace(true), "double close");
    }
}
const BYTES: [&[u8]; 9] = [b"", b"J", b"JO", b"JOB", b"JOB!", b"O", b"OB", b"B", b"X"];
fn main() {
    let mut checked = 0;
    let mut accepted = 0;
    for kind in [Transport::Packet, Transport::Stream] {
        let mut path = Vec::new();
        walk(kind, &mut path, &mut checked, &mut accepted);
    }
    println!("{checked} receive histories, {accepted} complete jobs. Every handle released once.");
    assert_eq!(accepted, 5);
}

fn walk(
    kind: Transport,
    path: &mut Vec<(usize, usize, u8)>,
    checked: &mut usize,
    accepted: &mut usize,
) {
    for data in 0..BYTES.len() {
        for count in 0..=4 {
            for bits in 0..4 {
                path.push((data, count, bits));
                *checked += 1;
                let cuts: Vec<_> = path.iter().map(|p| p.0).collect();
                let envelope = path[0].1 == 3
                    && path[1..].iter().all(|p| p.1 == 0)
                    && path.iter().all(|p| p.2 == 0);
                let stream = kind == Transport::Stream;
                let job = envelope
                    && (cuts == [3]
                        || stream && matches!(cuts.as_slice(), [1, 6] | [2, 7] | [1, 5, 7]));
                let pending = stream && envelope && matches!(cuts.as_slice(), [1] | [2] | [1, 5]);
                let closed: [Cell<bool>; 12] = std::array::from_fn(|_| Cell::new(false));
                let mut used = 0;
                let mut state = Outcome::Pending(Frame::new(kind));
                for &(d, n, flags) in path.iter() {
                    let Outcome::Pending(f) = state else {
                        panic!("early terminal")
                    };
                    let rights = closed[used..used + n].iter().map(Token).collect();
                    used += n;
                    state = f.receive(BYTES[d], rights, flags & 1 != 0, flags & 2 != 0);
                }
                assert_eq!(
                    (
                        matches!(state, Outcome::Job(_)),
                        matches!(state, Outcome::Pending(_))
                    ),
                    (job, pending),
                    "{kind:?} {path:?}"
                );
                assert!(closed[..used].iter().all(|c| c.get() != (job || pending)));
                drop(state);
                assert!(closed[..used].iter().all(Cell::get));
                *accepted += usize::from(job);
                if pending {
                    walk(kind, path, checked, accepted);
                }
                path.pop();
            }
        }
    }
}
