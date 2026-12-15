#!/bin/sh
set -eu
cd "$(dirname "$0")"
escrow_tmp=$(mktemp -d)
trap 'rm -rf "$escrow_tmp"' EXIT
uname -sm
if [ "$(uname -s)" = Darwin ]; then
    sw_vers
else
    head -3 /etc/os-release
    lscpu | grep -E 'Architecture:|Vendor ID:|Model name:|Model:|CPU part:' || true
    grep -m 1 'CPU part' /proc/cpuinfo || true
fi
rustc -V
rustc --edition 2024 --test src/lib.rs -o "$escrow_tmp/tests"
"$escrow_tmp/tests" --nocapture
rustc --edition 2024 --crate-type lib --crate-name topic139_escrow_counters src/lib.rs --out-dir "$escrow_tmp"
rustdoc --edition 2024 --test --crate-name topic139_escrow_counters src/lib.rs \
    --extern "topic139_escrow_counters=$escrow_tmp/libtopic139_escrow_counters.rlib"
rustc --edition 2024 examples/histories.rs -o "$escrow_tmp/histories" \
    --extern "topic139_escrow_counters=$escrow_tmp/libtopic139_escrow_counters.rlib"
python3 -V
python3 -c 'import sqlite3; print("SQLite", sqlite3.sqlite_version)'
python3 -B demo.py
python3 -B oracle.py "$escrow_tmp/histories"
python3 -B durable.py
