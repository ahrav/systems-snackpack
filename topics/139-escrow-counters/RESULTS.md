# Escrow results

Initial local checks passed five Rust tests, one doctest, 262,144 six-step
histories against the independent per-unit oracle, and twelve SQLite process
exits. Final committed-source runs on macOS and both Linux architectures are
pending and will be recorded before publication.

The checks cover fixed supply, two owners, trusted snapshots, serialized local
mutations, and process recovery with intact storage. Production performance,
WAN transport, permanent storage loss, membership changes, and hardware power
failure remain unmeasured.
