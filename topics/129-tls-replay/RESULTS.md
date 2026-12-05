# Results for December 5, 2026

All three hosts delivered the same nine request bytes to A before its handshake
finished and to B after its handshake finished. B and the client reported early
data rejected. OpenSSL's internal server cache and replay protection were active.
The script exercises one copied first flight per run over memory buffers.

| Host | OS | Rust | C compiler | OpenSSL | SQLite |
|---|---|---|---|---|---|
| Mac ARM64 | Darwin 25.6.0 | 1.93.1 | Apple Clang 21 | 3.5.9 | 3.54.0 |
| Linux ARM64 | Amazon Linux 6.12.115-140.210 | 1.98.1 | GCC 11.5 | 3.5.8 | 3.40.0 |
| Linux x86-64 | Amazon Linux 6.12.115-140.213 | 1.99.0 | GCC 11.5 | 3.5.8 | 3.40.0 |

## Count early admissions and effects separately

In the Rust model, A and B each receive the same early flight. Then one
ordinary retry arrives. All three events refer to the same reservation.

| Ticket policy | Early admissions | Seats without saved result | Seats with shared result |
|---|---:|---:|---:|
| Independent stores, both eligible | 2 | 3 | 1 |
| One shared store | 1 | 2 | 1 |
| Only A eligible | 1 | 2 | 1 |
| Decline early data | 0 | 1 | 1 |

The test enumerates 1,093 traces of length zero through six over A, B and
ordinary retry. Four policies and two result modes give 8,744 comparisons
per host. The independent formula counts distinct eligible domains and
ordinary attempts. A saved result caps effects at one. The prefix through
the last ordinary attempt determines its reply. The enumeration includes
late copies, multiple retries and traces with no delivery.

SQLite returned seat 1 after reopening. It rejected conflicting reuse.
A new ID and another caller created seats 2 and 3. The final row count was 3.

## Scope

The TLS fixture exercises one shared cache inside a process. The four policies
are sequential Rust models assuming atomic steps and retained state. SQLite
runs separately with sequential connections. These checks establish delivery
and effect counts under those conditions. HTTP 425, concurrent database writes,
process crashes, real replica coordination and network latency are outside the
experiment. The fixture deliberately sends a mutation early to expose the risk.
