#!/bin/sh
# Run from a checkout or from the extracted topic alone.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
uname -srm
rustc --version
python3 --version
python3 examples/recover.py
for opt in 0 3; do
    echo "opt-level=$opt"
    rustc --edition=2024 -C opt-level="$opt" --crate-name watch_overflow --crate-type lib src/lib.rs -o "$tmp/libwatch_overflow.rlib"
    rustc --edition=2024 -C opt-level="$opt" --test src/lib.rs -o "$tmp/tests"
    "$tmp/tests"
    rustc --edition=2024 -C opt-level="$opt" examples/schedules.rs --extern watch_overflow="$tmp/libwatch_overflow.rlib" -o "$tmp/check"
    "$tmp/check"
done
if [ "$(uname -s)" = Linux ]; then
    python3 examples/overflow.py
fi
