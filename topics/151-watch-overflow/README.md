# What this lesson is trying to teach

**151 · Correct cache invalidation when filesystem watch queues overflow**

When Linux reports lost events, suspend every cached answer that depends on
that queue. Resume after a complete rebuild survives validation.

## If you remember only these things

- All watches on one inotify instance share a queue.
- Handle `IN_Q_OVERFLOW` before looking up the watch descriptor. Its value is `-1`.
- Bypass cached hits and cached absences while coverage is uncertain.
- Serialize the final check and publication with invalidation. A scan can race a change.
- Expect convergence after a quiet interval. A new write can still precede its notification.

## A deleted deployment stays visible

A service caches names in two local directories. Linux inotify reports
filesystem events. The service creates one instance and adds a watch for each
directory. A watch descriptor (`wd`) identifies a watch within that instance.
Both directories share the same event queue.
[Linux inotify design](https://docs.kernel.org/filesystems/inotify.html)

The reader pauses. Temporary files in `build/` fill the queue. A deployment
deletes `live/blue`. Linux drops the delete notice. Replaying every surviving
event leaves `blue` in the cache indefinitely. The last named record concerns
`build/`, but the missing records could concern either directory. One marker
can cover multiple losses. The kernel gives it no name and sets `wd` to `-1`.
[Linux overflow record](https://github.com/torvalds/linux/blob/v6.12/fs/notify/inotify/inotify_user.c#L609-L630)
and [queue insertion](https://github.com/torvalds/linux/blob/master/fs/notify/notification.c#L93-L113)

![Disk, candidate and reader state for the lost delete and a concurrent creation](watch.png)

## One owner controls publication

1. On a loss, revoke the entire affected generation. A generation identifies
   the cache state a worker used when it started. Discard pending rename pairs
   and reject older work. While dirty, readers check disk or return a retryable
   error. An empty, validated listing can answer “absent”. A failed scan cannot.
2. Reestablish observation first. Here the owner closes the old instance,
   opens a new one, installs both watches and lists both directories privately.
   Listing first leaves a gap in which changes can escape observation. For a
   tree, watch each directory before listing its children. Handle moved-in
   subtrees the same way. On a watch or scan error, stay on fallback.
   [inotify(7), caveats and rename handling](https://man7.org/linux/man-pages/man7/inotify.7.html)
3. A worker finds `live/` empty. A deployment creates `green`. The owner
   processes that event before publication. Publishing the empty result now
   would hide a real name. A directory listing can omit concurrent additions.
   [POSIX directory iteration](https://man7.org/linux/man-pages/man3/readdir.3p.html)
4. Drain available notices. Reject the scan on a relevant event or another
   overflow. Compare the scan identity and replace the whole cache in one
   event-loop turn or under one lock. Otherwise an invalidation can occur
   between the comparison and publication. Repeat with a fresh identity.
   Bound retries during churn and keep direct lookups available.

The owner can guarantee that a processed invalidation defeats an older fill.
A notification can arrive just after the final drain. A stronger read
contract requires opening the file directly and handling the result. A coherent
view across files requires writer coordination or a snapshot.

## Run the example

From this directory, use Python 3.9+ and Rust 1.93+.

```sh
python3 examples/recover.py
sh examples/verify.sh
```

The [short model](examples/recover.py) prints the stale entry, the rejected
scan and the repaired answer.

```text
replay ['live/blue']
1 retry
2 ['live/green']
```

The [Rust cache](src/lib.rs) uses a fresh allocation for each scan. A late
worker holds a reference, so its identity cannot be recycled underneath it.
The owner revokes it on every change. The [history check](examples/schedules.rs)
derives read eligibility from the action log and compares every eligible
result to an independent two-name disk model. Expect 823,543 histories per
optimization level. From the repository root, run the Cargo checks with
`cargo test -p watch-overflow` and `cargo run -p watch-overflow --example schedules`.

On Linux, the script also runs [the kernel probe](examples/overflow.py).
To run just that test, use `python3 examples/overflow.py`. It creates a
private temporary directory, reads the queue limit and alternates creates
and deletes of one temporary file to avoid merging adjacent identical
events. It leaves system settings unchanged. The test caps the queue limit
at 131,072 and needs local storage with inotify support. Expect a marker
with `wd=-1`, zero delivered deletes for `blue`, a rejected empty scan and
a verified second listing containing only `live/green`. See [results](results.md).

## Choose the recovery scope

| Strategy | Use it when | Main cost |
|---|---|---|
| Recheck each named entry | Coverage is intact and names are independent | One lookup per distinct name. A rename can arrive in separate parts. |
| Rebuild the instance | Loss hides which entries changed | Visit every covered entry. Restore each watch. Busy writers can force retries. |
| Separate the instances | The build and deployment caches have independent dependencies | More descriptors and queues. Reconcile moves across them. |
| Poll periodically | Changes can bypass local notices, including remote writes | Repeated scans and a delay until the next successful pass. |

A larger queue absorbs longer bursts. It cannot recover a lost record.
Track overflow count, time spent bypassing, failed watch installations,
scan retries and disagreement with independent spot checks.
