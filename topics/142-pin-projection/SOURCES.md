# Primary sources

Read on 2026-12-18. The standard-library pages track current Rust, 1.100.1
on that date. The lesson is pinned to Rust 1.93.1, which provides every API
it uses. The pin-project page described version 1.2.0. The lesson cites it
for custom layouts and does not depend on the crate. [RESULTS.md](RESULTS.md)
names the Miri commits that ran.

- [Rust pinning contract](https://doc.rust-lang.org/std/pin/index.html) defines structural pinning, movement and destruction.
- [Option::as_pin_mut](https://doc.rust-lang.org/std/option/enum.Option.html#method.as_pin_mut) converts a pinned option into an optional pinned child. An empty slot stays `None`.
- [Pin::set](https://doc.rust-lang.org/std/pin/struct.Pin.html#method.set) drops the old value before storage reuse.
- [Future::poll](https://doc.rust-lang.org/std/future/trait.Future.html#tymethod.poll) defines wakeups and the completion boundary.
- [Local pinning](https://doc.rust-lang.org/std/pin/macro.pin.html) explains the storage lifetime of a local pin.
- [pin-project](https://docs.rs/pin-project/latest/pin_project/attr.pin_project.html) documents field selection and pinned destruction in custom wrappers.
- [Miri](https://github.com/rust-lang/miri) documents the experimental aliasing models and limits of execution evidence.
