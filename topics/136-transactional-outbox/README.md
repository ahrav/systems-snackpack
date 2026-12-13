# Transactional outbox crash windows

One order earns seven points. The order and event E42 commit together.
After a restart the relay knows that E42 is pending. Both a failed send
and a lost publish reply leave that row. Retrying the same ID covers both
histories. Mark it sent after broker acceptance under the required storage
and routing policy.

![A pending row can correspond to zero or one broker copies. A retry can produce a second copy.](retry.png)

A consumer acknowledgment covers a separate step. Commit the unique
receipt and the credit together. Apply the increment only if this
transaction inserted the receipt. An existing receipt with a different
payload signals producer misuse. Acknowledge after commit.

## Run from the workspace root

Use Python 3.9 or later with SQLite 3.24 or later. Keep assertions enabled.
The first three commands need no broker.

```sh
cd topics/136-transactional-outbox
python3 outbox.py
python3 crashes.py
cargo test -p topic136-transactional-outbox
```

Expect `2 14 7` for copies, sum of deliveries and actual points in the
in-memory example. The crash test exits eight writers at specified
transaction boundaries. The Rust tests compare receipts to the first
delivery of each ID and check failure on overflow.

For the integration test, put the [NATS server v2.15.3](https://github.com/nats-io/nats-server/releases/tag/v2.15.3)
binary on PATH. Run from the same topic directory.

```sh
python3 -m venv /tmp/points-client
/tmp/points-client/bin/python -m pip install nats-py==2.17.0
/tmp/points-client/bin/python jetstream.py "$(command -v nats-server)"
```

The script starts a private file-backed JetStream on loopback. In the
lost-reply case it publishes with an unobserved reply address. An independent
read verifies the stored bytes. The relay reopens the database and sends
the pending event. In a separate case it observes the confirmation and
discards progress before updating the row.

In every case a child commits the first credit and exits before acknowledging.
The consumer asks for the remaining deliveries. The pair `(1, 2)` means
a second delivery of stream record 1. The pair `(2, 1)` means a distinct
publication of the same grant. Order can vary. See [results](RESULTS.md).

## Operating limits

Use indexed polling for simple deployments. Short polls increase query load.
Claims that expire allow recovery, so two relays may send the same grant.
Log-based capture requires a restart position and enough retained log.
Sequence events by business key when order matters. Retain receipts through
the entire replay interval. Monitor oldest pending age and repeated errors.
Eventual delivery requires retries, retention and eventual processing.

This example fixes one subscriber and one balance. Scope receipt keys to
the subscriber and event in a shared table. A remote payment needs its own
stable key and reconciliation path. The broker test covers application
failures within one live server session. Replication, power loss and
long-term receipt expiry require separate tests.

## Sources

- [AWS outbox and dual writes](https://docs.aws.amazon.com/prescriptive-guidance/latest/cloud-design-patterns/transactional-outbox.html)
- [RabbitMQ publisher confirms and consumer acknowledgments](https://www.rabbitmq.com/docs/confirms)
- [SQLite transactions](https://www.sqlite.org/transactional.html) and [UPSERT](https://www.sqlite.org/lang_upsert.html)
- [JetStream redelivery](https://docs.nats.io/concepts/jetstream), [message ID window](https://docs.nats.io/learn/jetstream/your-first-stream) and [disk sync](https://docs.nats.io/learn/clustering/replication-and-r3)
- [PostgreSQL logical decoding and replay](https://www.postgresql.org/docs/current/logicaldecoding-explanation.html)
