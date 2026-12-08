# What this lesson is trying to teach

A quote request gets 120 ms for the trip from the client through the gateway to the price service and back. A gateway that waits 50 ms and starts a fresh 120 ms timeout can keep price busy after the caller leaves. Topic 131 shows how to charge both queues, limit the child call and release its worker.

## If you remember only these things

- Set a deadline before the first queue. Setup, queueing, work, retries and the return trip all spend the same time budget.
- At dispatch, subtract elapsed time and the reply reserve. Apply the dependency's cap. Skip a child with a zero budget.
- Measure elapsed time with a local monotonic clock. Send a remaining duration across machines.
- Propagate caller abandonment and enforce local expiry. Observe cancellation in the handler and release the slot on every exit.

## Follow the quote

An RPC is a call from one process to another. A timeout is a duration. A deadline is the instant when the caller stops waiting. A monotonic clock measures elapsed time without wall-clock adjustments. Each host has its own clock origin.

![Quote timeline through gateway dispatch, price admission and worker release](deadline.png)

The gateway queues for 30 ms and prepares the quote for 20 ms. It keeps 10 ms to serialize and send the reply. Price has an 80 ms cap. At t=50, the gateway offers `min(80, max(0, 120 - 50 - 10)) = 60 ms`. Price queues for 15 ms, leaving 45 ms at admission. If it spends the full 60 ms in its queue, the worker skips the job. An expired entry can still occupy queue memory until removal. Bound the queue and arrange prompt removal when that cost matters.

In the diagram, child dispatch and receipt coincide. With 4 ms of transit, a fresh 60 ms timer at the receiver expires at t=114 on the diagram's clock. The gateway keeps its local cutoff. A remote monotonic timestamp has no portable meaning. Absolute wall-clock deadlines require an explicit bound on clock disagreement to enforce a cross-host cutoff precisely. gRPC carries a relative duration in the HTTP/2 `grpc-timeout` header. Its encoding uses up to eight digits and a unit. Use the runtime's deadline API and check its language-specific propagation behavior. [Deadline guide](https://grpc.io/docs/guides/deadlines/) · [HTTP/2 wire protocol](https://github.com/grpc/grpc/blob/master/doc/PROTOCOL-HTTP2.md#requests)

At t=80 the client abandons the quote. The signal reaches price at t=82. Its worker started at t=65 and checks after each 8 ms chunk, at 73, 81 and 89. Its slot becomes free at 89. Of the 9 ms of post-abandonment work, 2 ms came from signal delivery and 7 ms from the next check. These times describe one idealized schedule. An OS can delay a thread beyond its requested sleep or checkpoint interval.

## Enforce the budget and stop the work

Start the parent timer when the request first enters the system. On dequeue, check the remaining time and the cancellation signal before dispatch. Bound the child by both the parent budget and its local cap. If there is a retry, repeat the calculation after backoff. For parallel children, each can share the same cutoff. Bound their combined capacity separately and cancel unused siblings.

Register a callback to cancel the child when the parent ends. Handle the race where the parent ends during registration. In the Python example, failed registration immediately calls `child.cancel()`. The price worker waits on a cancellation event or checks it between work chunks. The gateway and price handler each release their resources on exit. A durable background job needs its own ownership and completion policy.

The client and server can observe different outcomes. A deadline can expire while a successful reply is in transit. If a quote reserves stock, a timeout alone gives an unknown write outcome. Resolve the operation by ID or replay it through an idempotent interface. [gRPC cancellation](https://grpc.io/docs/guides/cancellation/) · [Python RPC context](https://grpc.github.io/grpc/python/grpc.html#grpc.RpcContext.add_callback) · [RPC termination](https://grpc.io/docs/what-is-grpc/core-concepts/#rpc-termination)

| Decision | Choose it when | Cost |
|---|---|---|
| Forward the whole remainder | The reply path is cheap and this child supplies the final answer | A slow child can consume the reply budget |
| Reserve reply time and cap the dependency | The gateway must assemble a reply or run a fallback | A large reserve rejects otherwise feasible work |
| Wake an interruptible wait on cancellation | A worker waits for a result, timer or resource | Registration and cleanup must handle races |
| Check between bounded chunks | CPU work or an API can stop only at specific points | Short chunks add checks. Long chunks increase wasted work |

## Reproduce

From this directory, use a Rust compiler supporting edition 2024, Python 3.9 or later compatible with the pinned wheel, and a loopback interface.

```sh
python3 -m venv /tmp/quote-grpc-env
/tmp/quote-grpc-env/bin/python -m pip install grpcio==1.76.0
PYTHON=/tmp/quote-grpc-env/bin/python sh run.sh
```

For the budget calculation alone, run this standard-library example.

```sh
python3 - <<'PY'
def offer(deadline, now, reserve, cap):
    return min(cap, max(0, deadline - now - reserve))

budget = offer(120, 50, 10, 80)
start = 50 + 15
print("sent", budget, "left at worker", 50 + budget - start)
print("offer after long queue", offer(120, 115, 10, 80))
for chunk in (1, 8):
    stop = start
    while stop < 82:
        stop += chunk
    print("chunk", chunk, "release", stop, "work after caller left", stop - 80)
PY
```

Expect 60 ms sent, 45 ms left at admission and a zero offer after the long queue. Worker release occurs at 82 or 89 ms. The Rust model prints the 89 ms trace. The Python oracle counts individual milliseconds and compares the dispatch offer, start decision, end time and outcome. A stop observed at a completion boundary takes precedence. The model accepts a price-side cancellation receipt time. The live example tests gateway cancellation while queued.

The two gRPC servers listen on separate loopback ports. Each timed call waits until the price handler has entered. The client abandons after a requested 0, 2, 4 or 6 ms. Compare a worker woken by an event with a worker that checks after sleeping 8 ms. The harness records caller cancellation, price notification and release in one process on a single monotonic clock. Four additional controls cover success after queueing, child-cap expiry, caller abandonment in the gateway queue and reserve exhaustion. The live harness sets its own constants. Its gateway waits 30 ms before dispatch, reserves 100 ms for the reply and caps the child at 4 s, or at 80 ms in the child-cap control. The queue-abandonment control waits until the caller cancels. The reserve control sends a 100 ms request. After the wait it has a nominal 70 ms, 30 ms short of the reserve, so the reserve check runs before the caller's deadline under up to about 70 ms of scheduling delay. The 10 ms reserve belongs to the worked example above. A real trace across hosts requires correlation and a clock-error bound before subtracting timestamps. See [results](RESULTS.md).
