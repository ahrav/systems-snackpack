# What this lesson is trying to teach

Topic 129 covers TLS 1.3 early data. A single-use ticket can work perfectly
while the same request reserves two seats. One copy arrives before the
handshake completes. The client sends the other after a different handshake.

## If you remember only these things

- Rejection describes one connection. Another replica may already have acted.
- Ticket consumption limits early admissions. An operation ID identifies one
  customer intent across attempts, tickets and replicas.
- Send early data only for operations whose replay costs and effects are acceptable.
- For reservations, wait for the handshake and preserve the operation ID on
  every retry. Commit the reservation and its result together.

## One ticket, two deliveries

A TLS handshake establishes keys and authenticates peers according to the
connection policy. A prior connection can give the client a session ticket
associated with a shared secret. On resumption the client can encrypt early
data using that secret and its first handshake message, the ClientHello.
Sending the request before receiving the server's reply can save a round trip.
These bytes predate any fresh contribution from the server. A copy can pass
the same integrity check. Early data also lacks forward secrecy against later
compromise of the resumption secret.

![A consumes T. B rejects early data. Retrying K on B returns seat 1 only when both share the result.](replay.png)

Suppose a service mistakenly accepts "reserve one seat" as early data. A gets
a copy first, consumes T and acts before the client proves it can finish that
handshake. The client connects to B. B sees T spent, declines early data and
completes the handshake. The client resends K. The ordinary request bypasses
the ticket check. A shared ticket store admitted one early copy and the
application received K twice.

## Choose the acceptance policy

| Control | Benefit | Cost or limit |
|---|---|---|
| Decline early data or defer the effect until the client finishes | A copied first message alone cannot authorize a reservation | Gives up early processing. Lost responses can still cause retries. |
| Atomically consume a ticket in a shared store | One early admission across participating replicas | Stores outstanding tickets and coordinates consumption. Decline early data during uncertainty. |
| Allow each ticket only in its assigned zone | Coordination stays inside that zone | Other zones decline early data. Independent caches that all accept T can admit one copy per cache. |
| Record validated ClientHello identities for a bounded window | Tracks recent attempts and permits ticket reuse | Requires freshness checks and atomic recording. Decline early data after state loss until the missing interval expires. |

Sharing ticket decryption keys lets several servers recognize a ticket.
They still need a common decision about whether it was spent. A separate
lookup and insert lets two racing servers both observe an unused ticket.
With ClientHello recording, use an authenticated field such as the validated
binder, which proves possession of the resumption secret for the original
message. A field the sender can vary without invalidating the binder makes
a poor replay identifier.

Allow a public seat-map read early only after reviewing repeated work,
rate limits, logging, timing disclosure and access policy. Idempotence means
repeating an operation has the same intended effect. Even a read can be
expensive. For a reservation, complete the handshake and authenticate and
authorize each attempt before fetching or creating a result.

## Two rejection signals

TLS early-data rejection applies to that connection. After the handshake,
the application decides whether to resend. A different negotiated application
protocol may require a different encoding. TLS libraries should leave that
decision to the application.

HTTP 425 Too Early declines a request exposed to replay. Retry outside early
data. An intermediary forwarding a request received early before the client
handshake completes marks it with `Early-Data: 1` and preserves existing
marks. A completed backend handshake cannot establish freshness on a previous
hop. An origin unable to process a marked request safely returns 425.
Without additional knowledge clients must keep unsafe or unknown HTTP methods
out of early data.

## One row per reservation

In [seats.py](seats.py), the row is both the reservation and the saved reply.
The unique key is (caller, operation ID). The show identifies the request
details. A conflict on the key preserves the original row. Read its seat,
check the show and commit before returning. A lost reply leaves the result
available to a retry. A different show under the same key is an error.
A new ID creates a new reservation.

Every replica must consult the same authoritative record. Keep it for the
supported retry period and specify what happens to expired IDs. Deleting a
record and accepting the same ID again allows a second effect. Payments or
other effects outside the transaction require their own duplicate handling.
This example assumes an authenticated caller and unlimited seats.

## Run

Use Rust with edition 2024, a C compiler, pkg-config, OpenSSL 3.5 with headers
and Python 3 with SQLite 3.24 or newer. On macOS the script uses Homebrew
openssl@3.5. Run the script from this folder.

```sh
sh run.sh
```

The script creates a temporary localhost certificate, trusts it only in this
client and checks the hostname. [flight.c](flight.c) delivers the same TLS
bytes to two server objects sharing one OpenSSL session cache in memory.
The client exchanges the rest of the handshake only with B. The trace shows both deliveries.

```text
A: reserve K before handshake completion
B: early data rejected
B: reserve K after handshake completion
```

The [Rust model](src/main.rs) runs separately. In the repository root use
`cargo run -p topic129-tls-replay` and `cargo test -p topic129-tls-replay`.
The program always includes one ordinary retry, even when both replicas accept
early data. That row models a lost response. Compare all four policies in
[the results](RESULTS.md).

Run `python3 seats.py` here to test the application rule alone. Expect
`retry=1 conflict=rejected new_key=2 other_caller=3`. Each attempt opens the
same database file on a new connection.

## Primary sources

- [Original TLS 1.3 replay analysis, RFC 8446 §8](https://www.rfc-editor.org/rfc/rfc8446.html#section-8)
- [Replacement TLS 1.3 specification, RFC 9846 §2.3](https://www.rfc-editor.org/rfc/rfc9846.html#section-2.3),
  [retransmission §4.3.10](https://www.rfc-editor.org/rfc/rfc9846.html#section-4.3.10)
  and [replay defenses §8](https://www.rfc-editor.org/rfc/rfc9846.html#section-8)
- [HTTP early data and 425, RFC 8470 §§4–5](https://www.rfc-editor.org/rfc/rfc8470.html#section-4)
- [OpenSSL early data and internal replay protection](https://docs.openssl.org/3.5/man3/SSL_read_early_data/)
- [SQLite UPSERT](https://sqlite.org/lang_upsert.html) and
  [Python transaction context manager](https://docs.python.org/3/library/sqlite3.html#how-to-use-the-connection-context-manager)
