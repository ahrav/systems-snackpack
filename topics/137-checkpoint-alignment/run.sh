#!/bin/sh
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -f "$tmp/test" "$tmp/libtopic137_checkpoint_alignment.rlib" && rmdir "$tmp"' EXIT
uname -sm
if [ "$(uname -s)" = Darwin ]; then
    sysctl -n machdep.cpu.brand_string || echo "CPU brand unavailable"
    sw_vers
else
    head -3 /etc/os-release
    lscpu | grep -E 'Architecture:|Vendor ID:|Model name:|Model:|CPU part:' || true
    grep -m 1 'CPU part' /proc/cpuinfo || true
fi
rustc -V
rustc --edition 2024 --test src/lib.rs -o "$tmp/test"
"$tmp/test" --nocapture
rustc --edition 2024 --crate-type lib --crate-name topic137_checkpoint_alignment src/lib.rs --out-dir "$tmp"
rustdoc --edition 2024 --test --crate-name topic137_checkpoint_alignment src/lib.rs \
    --extern "topic137_checkpoint_alignment=$tmp/libtopic137_checkpoint_alignment.rlib"
python3 demo.py
python3 experiment.py
