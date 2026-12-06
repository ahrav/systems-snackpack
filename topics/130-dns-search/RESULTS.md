# Lookup measurements

Each Linux host ran glibc 2.34 against one private UDP responder on loopback.
All 128 question sequences and returned results matched the model per host.
The table gives median [minimum, maximum] milliseconds. The responder
requested a 5 ms sleep for each reply. Only policies returning the intended
address for the workload enter the timing comparison.

| Only record | Policy | A questions | AArch64 | x86-64 |
|---|---|---:|---:|---:|
| Bare | ndots:5 | 4 | 20.59 [20.58, 20.70] | 30.04 [22.42, 37.62] |
| Bare | ndots:2 | 1 | 5.23 [5.23, 5.24] | 7.73 [5.32, 10.29] |
| Bare | Final dot | 1 | 5.24 [5.23, 5.25] | 8.53 [5.28, 10.58] |
| First suffix | ndots:5 | 1 | 5.25 [5.24, 5.26] | 5.36 [5.27, 5.39] |
| First suffix | ndots:2 | 2 | 10.38 [10.37, 10.46] | 13.09 [11.68, 15.65] |

For the bare-only workload, both one-question policies beat search first.
They tie on question count. Their latency ranges overlap. For the
suffix-only workload, search first wins. A final dot fails that workload.
Both-record policies can yield different destinations even in one question.

One loss control per host had zero added reply delay. Dropping the first
question changed the path from 1230 to 11230. With two attempts and a
one-second timeout the time rose from 0.301 to 1001.551 ms on AArch64 and
from 0.396 to 1003.167 ms on x86-64.

## Controls and limits

Code revision `53cb4764c1412f2e6beca0c30f69d85e6616545b`. Each trial starts a fresh C process and
uses a fresh server socket. CLOCK_MONOTONIC brackets only res_nsearch.
Exclude one warmup per policy and workload. Use each permutation of three
policies once and alternate the two-policy order three times. Each policy
has six samples. Call a timing winner only for disjoint observed ranges.
Overlapping ranges leave the timing order unresolved. These are descriptive
comparisons. Host scheduling and actual sleep duration are uncontrolled.

The fixture measures one IPv4 A query type and serial search with positive
answers, NXDOMAIN and one dropped question. The macOS run tests the model.
Dual-stack scheduling, caches, upstream recursion, Pod networking, TLS
and time to connect require separate measurements. The timings include
the local responder and the injected delay. They do not rank CPU designs.
