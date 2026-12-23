-- PostgreSQL 17 primary. Check status and position order before using distances.
WITH sample AS MATERIALIZED (SELECT pg_current_wal_lsn() AS head)
SELECT slot_name, slot_type, active, wal_status, safe_wal_size,
       restart_lsn, confirmed_flush_lsn,
       pg_wal_lsn_diff(head, confirmed_flush_lsn) AS ack_gap_bytes,
       pg_wal_lsn_diff(head, restart_lsn) AS restart_span_bytes
FROM pg_replication_slots CROSS JOIN sample
ORDER BY restart_lsn NULLS LAST;
