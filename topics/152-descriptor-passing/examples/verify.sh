#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
uname -smr
rustc -V
for level in 0 3; do
    echo "opt-level=$level"
    rustc --edition 2024 -C opt-level="$level" --test src/lib.rs -o "$tmp/test"
    "$tmp/test"
    rustc --edition 2024 -C opt-level="$level" --crate-type lib --crate-name descriptor_passing src/lib.rs -o "$tmp/lib.rlib"
    rustc --edition 2024 -C opt-level="$level" --extern descriptor_passing="$tmp/lib.rlib" examples/frames.rs -o "$tmp/frames"
    "$tmp/frames"
done
if [ "$(uname -s)" = Linux ]; then
    python3 --version
    python3 examples/partial.py
    python3 examples/pipes.py
fi
