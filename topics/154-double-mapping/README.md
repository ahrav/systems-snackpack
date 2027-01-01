# Double mapping a circular buffer

A pipe holds `ABCDEFGH`. The empty ring has three bytes left before its
write position wraps. A single read into two adjacent shared views writes
`ABC` at the end of the file and `DEFGH` at the beginning.

![The two views share a backing file. The highlighted input starts three bytes before the boundary.](ring.png)

## Run

From this directory, use Rust 1.93 or later, a C11 compiler, Python 3.8+
and macOS or Linux with a base page size that divides 65,536.

```sh
cc -std=c11 -Wall -Wextra -Werror -O2 examples/wrap.c -o wrap
./wrap
cargo test -p double-mapping
sh examples/verify.sh bench
```

Expect `received=8 next=5` and `end=ABC start=DEFGH`. The verification
script runs both optimization levels. Omit `bench` to skip timing.

## Bounds

For capacity C and starting offset s in [0, C), each virtual offset
s + j refers to file byte (s + j) % C. A span of at most C bytes visits
each backing byte at most once. Its end fits inside the reservation.
Byte C + 1 of a longer request would overwrite the first slot.

Track occupancy separately. Cap producer input at C minus occupancy and
consumer reads at the published count. Advance by actual progress. The
[portable Rust queue](src/lib.rs) supplies disjoint regions of one allocation
to a vectored reader. Its tests compare the logical bytes with a queue after
each step. [Rust slices](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html)
require proof of a single allocation even when the addresses are consecutive.

## Mapping and lifetime

The [pipe example](examples/wrap.c) sizes one temporary file and reserves two
pages with no access. Each half then maps file offset zero with shared writes.
`MAP_FIXED` can replace an existing mapping. Keep the reservation through both
replacements. Production code should check the length multiplication and
file offset conversion, release partial mappings on failure and prevent file
shrink. Access beyond the file can raise `SIGBUS`. The examples exit on failure.

Each file byte has two addresses. Reuse waits for all readers of either
address. This demo has one owner. A concurrent single-producer,
single-consumer ring needs ordered publication of completed writes and
completed reads. The [kernel circular buffer guide](https://www.kernel.org/doc/html/latest/core-api/circular-buffers.html)
describes the ordering. The [BPF ring](https://docs.kernel.org/bpf/ringbuf.html#design-and-implementation)
uses adjacent mappings and a separate reservation and commit protocol.

See [Linux mmap](https://man7.org/linux/man-pages/man2/mmap.2.html),
[Apple mmap](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/mmap.2.html),
[read](https://man7.org/linux/man-pages/man2/read.2.html),
[readv](https://man7.org/linux/man-pages/man2/readv.2.html) and
[the comparison](results.md).
