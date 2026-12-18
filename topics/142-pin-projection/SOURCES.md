# Primary sources

- [Rust pinning contract](https://doc.rust-lang.org/std/pin/index.html) defines structural pinning, movement and destruction.
- [Option::as_pin_mut](https://doc.rust-lang.org/std/option/enum.Option.html#method.as_pin_mut) projects the borrowed slot into its child.
- [Pin::set](https://doc.rust-lang.org/std/pin/struct.Pin.html#method.set) drops the old value before storage reuse.
- [Future::poll](https://doc.rust-lang.org/std/future/trait.Future.html#tymethod.poll) defines wakeups and the completion boundary.
- [Local pinning](https://doc.rust-lang.org/std/pin/macro.pin.html) explains the storage lifetime of a local pin.
- [pin-project](https://docs.rs/pin-project/latest/pin_project/attr.pin_project.html) documents field selection and pinned destruction in custom wrappers.
- [Miri](https://github.com/rust-lang/miri) documents the experimental aliasing models and limits of execution evidence.
