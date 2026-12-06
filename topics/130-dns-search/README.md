# What this lesson is trying to teach

Topic 130 covers DNS search-path amplification. A call to `api.example.test`
can ask about three other names before it reaches the intended one. If one
of them resolves, the client can choose a different destination.

## If you remember only these things

1. In glibc, `ndots` sets the threshold for trying the name as written first.
   A final dot makes it the only candidate.
2. Count candidate names, record types and repeated sends separately.
3. Measure which name won and which peer the client contacted. Equal success
   rates and question counts can hide a destination change.
4. Preserve the intended TLS and HTTP identity when making a DNS lookup absolute.

## Predict the selected address

A stub resolver sends DNS questions on the client's behalf. Consider a
configuration like the [Kubernetes Pod example](https://kubernetes.io/docs/concepts/services-networking/dns-pod-service/).

```text
search shop.svc.cluster.local svc.cluster.local cluster.local
options ndots:5
```

The input has two dots. With search enabled, glibc tries each suffix in order
before the bare name. At `ndots:2` the threshold is met, so glibc tries the
bare name first. A negative answer can still lead to search. A final dot
specifies the DNS root. All questions on the wire name a complete path to
the root. The spelling of the input controls which paths the stub constructs.
See [resolv.conf(5)](https://man7.org/linux/man-pages/man5/resolv.conf.5.html)
and [glibc 2.34 search](https://github.com/bminor/glibc/blob/release/2.34/master/resolv/res_query.c).

![Four A questions with search first and one with an absolute input](search.png)

Let the bare name return 192.0.2.10 and the first suffixed name return
192.0.2.20 when present. Every missing name returns NXDOMAIN, meaning the
name does not exist. Each cell shows the final octet and the question count.

| Available records | ndots:5 | ndots:2 | Final dot |
|---|---|---|---|
| Bare only | .10 in 4 | .10 in 1 | .10 in 1 |
| First suffix only | .20 in 1 | .20 in 2 | Missing in 1 |
| Both | .20 in 1 | .10 in 1 | .10 in 1 |
| Neither | Missing in 4 | Missing in 4 | Missing in 1 |

The third row gives one successful question under every policy. If the client
needs .10, the first policy returns the wrong address. A configured
[CoreDNS hosts entry](https://coredns.io/plugins/hosts/) can supply such an
early answer. The table describes a synthetic zone.

## Account for time and traffic

A asks for IPv4 and AAAA for IPv6. Four sequential candidates at 5 ms per
reply cost about 20 ms. Sending both types once per candidate produces eight
questions. Overlapping requests can share the same wait. Sum actual sends
across the visited names and types. Measure the intervals that delay the
first connection attempt separately.

A prompt NXDOMAIN can let search continue. NODATA means the requested type
is absent. SERVFAIL means the server could not answer. Silence can cost a
timeout and another send. Error handling can shorten search. With one server,
two attempts and a one-second timeout, dropping only the first question adds
about a second here. Multiple servers and application retries change the
total. A per-attempt timeout alone cannot bound connection setup. See the
[glibc send loop](https://github.com/bminor/glibc/blob/release/2.34/master/resolv/res_send.c).

## Run the checks

From this directory, run `sh run.sh`. It needs Rust with edition 2024 support.
Linux also needs glibc development headers, a C compiler, Python 3.9+ and
loopback UDP. The wrapper builds in a temporary directory. The C fixture sets
up one private glibc resolver state per process. It leaves host DNS unchanged.

```sh
sh run.sh > trace.txt
grep -E 'comparisons|median|min|max|no-loss|drop-first' trace.txt  # Linux
```

The Rust program prints five fields. They are the record mask, ndots,
final-dot flag, ordered candidate IDs and predicted address. ID 0 is the
bare name. IDs 1 to 3 follow the configured suffix order. Bit i of the
mask means candidate i has an A record. On macOS the wrapper prints these
predictions after two unit tests.

On Linux, Python serves a zone built from each mask. glibc decides what to
ask next. The test compares the full observed question sequence and the
returned address against Rust for all 16 masks, four thresholds and both
spellings. Expect 128 matches, path 1230 for the bare-only search and 11230
when the first question is dropped. See [results](RESULTS.md) for the timing
controls, ranges and limits.

## Choose a policy

For a fixed external dependency, use a rooted DNS input if the client exposes
that setting. Retain the intended hostname for certificate verification, TLS
Server Name Indication and HTTP authority. [RFC 6066 §3](https://www.rfc-editor.org/rfc/rfc6066.html#section-3)
specifies a hostname without a final dot for SNI.

For namespace-relative services, keep the required suffixes. Test bare,
suffix-only, overlapping and missing records before changing a Pod's ndots.
Shortening the search list removes candidate names for all affected callers.
A recursive server's [negative cache](https://www.rfc-editor.org/rfc/rfc2308.html#section-5)
can save upstream work while the stub still sends the negative questions.

Inspect `/etc/resolv.conf` inside the workload and identify the application's
resolver. Capture question names, types, reply codes, timings, selected peer
and first connect time. Changing suffixes reveal search. Repeated questions
can be retries or separate callers. Correlate them with one call. A DNS
utility, another libc, a cache or a client runtime can take a different path.
