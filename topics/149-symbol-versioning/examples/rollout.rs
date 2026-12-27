//! Compare the original worker, the new worker and an old object linked again.
use symbol_versioning::{Library, Version::*};

fn main() {
    let old = Library {
        default: Fixed,
        nodes: &[Fixed],
        exports: &[Fixed],
    };
    let dual = Library {
        default: Sized,
        nodes: &[Fixed, Sized],
        exports: &[Fixed, Sized],
    };
    for (label, client) in [
        ("shipped", old.link(Fixed)),
        ("new", dual.link(Sized)),
        ("relinked", dual.link(Fixed)),
    ] {
        let client = client.unwrap();
        println!(
            "{label} old={:?} dual={:?}",
            client.check(&old),
            client.check(&dual)
        );
    }
}
