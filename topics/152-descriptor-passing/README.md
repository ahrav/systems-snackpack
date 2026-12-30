# 152. Unix socket descriptor passing on a partial receive

A worker needs the tag `JOB` and three output descriptors. It owns every
descriptor that Linux returns, even if it rejects the job. Collect all returned
`SCM_RIGHTS` handles before checking flags, tag or count.

![The worker closes the one delivered descriptor on rejection.](ownership.png)

The sender keeps its descriptors. Each delivered copy has its own number in
the receiving process and refers to the same open file description as the
original. File offsets are shared. Request `MSG_CMSG_CLOEXEC` at receipt to
set close-on-exec on each new descriptor.

| Receive | Action |
| --- | --- |
| `MSG_CTRUNC` | Reject. Close the delivered subset. Linux releases excess references. |
| `MSG_TRUNC` on a sequenced packet | Reject even if the visible bytes spell `JOB`. The discarded suffix may change their meaning. |
| First stream read gives `J` and three handles | Hold them while reading `OB`. Release on cancellation, timeout or EOF. |
| Extra rights on the continuation | Reject and release both sets. Abort the invalid stream. |

Use one sequenced packet per small, bounded job. A byte stream requires
explicit framing. Here the sender attaches rights to the first byte.
Limit each read to the remaining tag length. Inspect control data every time.
Check descriptor roles before starting real work. This example uses known
pipe writers and tests ownership only.

```sh
# From this directory, with Rust 1.93+ and Python 3 on Linux
sh examples/verify.sh
# Run the minimal truncation example separately on Linux
python3 examples/partial.py
```

Expect `b'JOB' 1 CTRUNC True accept False`. The probe uses `CMSG_LEN` for
one integer to induce a short receive. Allocate with `CMSG_SPACE` for the
full set in a receiver. Padding can fit another integer. Count the actual
returned descriptors. See [results](results.md).

## Sources

- [unix(7)](https://man7.org/linux/man-pages/man7/unix.7.html) and
  [dup(2)](https://man7.org/linux/man-pages/man2/dup.2.html) explain shared open file descriptions.
- [recvmsg(2)](https://man7.org/linux/man-pages/man2/recvmsg.2.html) and
  [cmsg(3)](https://man7.org/linux/man-pages/man3/cmsg.3.html) define flags and buffer sizes.
- Linux 6.12 [installs descriptors before reporting truncation](https://github.com/torvalds/linux/blob/v6.12/net/core/scm.c#L313-L370)
  and [detaches rights on the first consuming stream read](https://github.com/torvalds/linux/blob/v6.12/net/unix/af_unix.c#L2890-L2915).
- [pipe(7)](https://man7.org/linux/man-pages/man7/pipe.7.html) defines end of file after the last writer closes.
