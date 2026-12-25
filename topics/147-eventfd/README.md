# Topic 147. Linux eventfd coalescing and lost wakeups

Read the normal eventfd counter before the last queue check. A producer
publishes a job under the queue mutex, unlocks, then writes one to eventfd.
One reactor owns reads. It takes jobs under the same lock and runs them
outside the lock. Keep the descriptor open until all producers finish.

## Run

From the workspace root, run the Rust checks and the two-job example.

```sh
cargo test -p reactor-wake -- --nocapture
cargo run -p reactor-wake --example wake
```

The example injects B immediately after a read. The first turn reads one
and takes both jobs. The second reads one and takes an empty batch.

On Linux, run the kernel demonstration with Python 3.10 or newer.

```sh
python3.11 topics/147-eventfd/examples/wake.py
```

Both runs start with A pending and the counter at one. The producer adds B
between the two reactor operations. The last column uses a zero-timeout
epoll poll, so the failure completes immediately.

| First operation | Value read | Jobs taken | Queue left | Readable |
| --- | ---: | --- | --- | --- |
| Take the batch | 2 | A | B | No |
| Read eventfd | 1 | A, B | Empty | Yes |

In the first order the reactor consumes both notifications after taking A.
B can wait indefinitely. In the second order B either joins the batch or
arrives after the queue check. In that later case its producer owes a fresh
write. If a budget leaves jobs queued, `Turn::again` schedules the next
check locally. The caller must honor that flag before blocking.

## Scope and costs

Use a normal nonblocking eventfd with close-on-exec and level-triggered
`EPOLLIN`. A read returns the accumulated 64-bit value and resets it.
`EveryJob` writes once per job. `WhenEmpty` assigns the write to the first
producer in a burst under the queue lock. A stalled producer can delay
the whole burst. Both policies require that the responsible writer finishes.

On read `WouldBlock`, check the queue anyway. On a unit write it means the
counter was full. The sole reader will check the already published work.
The callbacks retry interruptions. A hard write error leaves publication
intact. Arrange another wake or fail the reactor before it sleeps.
The example assumes a live reactor, finite input and an unpoisoned mutex.
Production code also needs admission limits, shutdown and descriptor lifetime
management. See [results](results.md) for the bounds of the tests.

## Sources

- [Linux eventfd](https://man7.org/linux/man-pages/man2/eventfd.2.html) specifies reads, writes and saturation.
- [Linux epoll](https://man7.org/linux/man-pages/man7/epoll.7.html) covers readiness and fairness.
- [Linux eventfd implementation](https://github.com/torvalds/linux/blob/v6.12/fs/eventfd.c) shows how reads consume the counter.
- [glibc eventfd flags](https://codebrowser.dev/glibc/glibc/sysdeps/unix/sysv/linux/bits/eventfd.h.html) lists the flags used by the native test.
- [Rust Mutex](https://doc.rust-lang.org/std/sync/struct.Mutex.html) describes exclusive access to the queue.
- [Python os.eventfd](https://docs.python.org/3/library/os.html#os.eventfd) documents the Linux demonstration.
