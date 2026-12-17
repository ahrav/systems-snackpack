# Sources

Read on 2026-12-17.

- [Vitess v23 Reshard](https://vitess.io/docs/23.0/reference/vreplication/reshard/): source write stop, catch-up through the stopping position, reverse replication, and cleanup.
- [Vitess Life of a Stream](https://vitess.io/docs/23.0/reference/vreplication/internal/life-of-a-stream/): consistent copy chunks, log positions, and catch-up between copy steps.
- [MongoDB Sharded Cluster Balancer](https://www.mongodb.com/docs/manual/core/sharding-balancer-administration/): source-owned writes during range copying, synchronization before metadata update, and later cleanup.
- [SQLite transactions](https://www.sqlite.org/lang_transaction.html): BEGIN IMMEDIATE and write transaction serialization.
- [SQLite atomic commit](https://www.sqlite.org/atomiccommit.html): transaction recovery and filesystem assumptions. The experiment injects application process exits; its observations apply to that failure model.
