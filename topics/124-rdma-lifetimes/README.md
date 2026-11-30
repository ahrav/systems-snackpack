# RDMA registered-buffer lifetimes

A writes from its registered source into slot 7 on B. On a reliable connected queue pair, an individually signaled, non-inline write keeps A's source busy through the matching work completion. An inline post copies the source on submission. Neither event proves B's application has consumed the record. [Send requests](https://man7.org/linux/man-pages/man3/ibv_post_send.3.html) · [Completion status](https://man7.org/linux/man-pages/man3/ibv_poll_cq.3.html)

![Conditions for reusing slot 7](lifetime.png)

A cooperative writer closes admission for the grant, drains every accepted write, then explicitly releases the slot and generation. B waits for that release and its own local users. A checks both the queue pair and request ID because each queue in the example uses the same request number. An old generation's release has no effect. Each event handler runs to completion. A real posting path must serialize the cutoff with admission and account for the accepted prefix of a failed batch.

A long-lived region saves registration work across requests. Its remote key can authorize future writes even after a local completion. A memory window can narrow that authority. Retire the old grant and account for earlier work before reuse. A timed-out or failed transfer needs recovery and may leave B's data incomplete. [Registration](https://man7.org/linux/man-pages/man3/ibv_reg_mr.3.html) · [Memory windows](https://man7.org/linux/man-pages/man3/ibv_alloc_mw.3.html)

From the workspace root:

```sh
cargo run -p topic124-rdma-lifetimes
cargo test -p topic124-rdma-lifetimes
python3 topics/124-rdma-lifetimes/oracle.py target/debug/topic124-rdma-lifetimes
```

The example prints `bclrsar` and reuse bits `0000001`. Both writes start accepted on separate queue pairs. Events a and b poll success on queues 0 and 1. Event e polls an error on queue 0. Event c closes admission, l finishes local use, s delivers a stale release, and r sends and delivers the current release if permitted. One writer, one slot and one current generation are implicit in the connection. The model treats matching release delivery as atomic and keeps failed grants quarantined. See RESULTS.md for validation and scope.
