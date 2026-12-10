#!/usr/bin/env bash
# Requires PostgreSQL 16 server/client binaries and Python 3.
set -euo pipefail
cd "$(dirname "$0")"
cluster_dir=$(mktemp -d /tmp/cdc134.XXXXXXXX)
export PGHOST="$cluster_dir" PGPORT=55434 PGUSER="$(id -un)" PGDATABASE=postgres
export PGCONNECT_TIMEOUT=5 PGOPTIONS='-c statement_timeout=20000'
started=false
cleanup() {
    if "$started"; then
        pg_ctl -D "$cluster_dir/data" -m fast -w stop >/dev/null || return
    fi
    rm -rf "$cluster_dir"
}
trap cleanup EXIT
initdb -D "$cluster_dir/data" -A trust --no-locale --encoding=UTF8 > "$cluster_dir/init.log"
pg_ctl -D "$cluster_dir/data" -l "$cluster_dir/server.log" \
    -o "-c listen_addresses='' -k $cluster_dir -p $PGPORT -c wal_level=logical" -w start >/dev/null
started=true
postgres --version
python3 native.py "$cluster_dir"
