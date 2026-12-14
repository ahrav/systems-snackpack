#!/bin/sh
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -f "$tmp/test" "$tmp/libtopic138_observed_remove_set.rlib" && rmdir "$tmp"' EXIT
uname -sm
if [ "$(uname -s)" = Darwin ]; then
    sw_vers
else
    head -3 /etc/os-release
    lscpu | grep -E 'Architecture:|Vendor ID:|Model name:|Model:|CPU part:' || true
    grep -m 1 'CPU part' /proc/cpuinfo || true
fi
rustc -V
rustc --edition 2024 --test src/lib.rs -o "$tmp/test"
"$tmp/test" --nocapture
rustc --edition 2024 --crate-type lib --crate-name topic138_observed_remove_set src/lib.rs --out-dir "$tmp"
rustdoc --edition 2024 --test --crate-name topic138_observed_remove_set src/lib.rs \
    --extern "topic138_observed_remove_set=$tmp/libtopic138_observed_remove_set.rlib"
python3 -V
python3 -c 'import sqlite3; print("SQLite", sqlite3.sqlite_version)'
python3 rejoin.py
python3 -B restart.py
python3 stability.py
