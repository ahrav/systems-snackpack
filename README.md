# Systems Snackpack

Executable notes from an advanced systems curriculum.

Each topic is a Rust crate. The crate contains code, tests, benchmarks, concise
references, and round notes. It does not store lesson transcripts.

## Run the workspace

```bash
cargo test --workspace --lib --examples
cargo test --workspace --doc
cargo bench --workspace --no-run
```

## Repository rules

- Topic IDs are permanent. Continue with the next untaught ID each day.
- Append 50 new topics to [the catalog](TOPICS.md) at the end of every batch.
  Never cycle back to the beginning.
- [Topic 144](topics/144-http-range-assembly/) covers HTTP range assembly.
- Public Rust APIs carry rustdoc. Doctests, tests, and benchmark programs must compile.
- Measurement notes name the machine, toolchain, flags, input, and result.

See [documentation rules](DOCUMENTATION.md) for the writing and verification gate.
