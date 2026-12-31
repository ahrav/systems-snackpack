#!/bin/sh
# Run from the crate root with rustc 1.93+ and Python 3.
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
uname -smr
rustc -V
python3 examples/trace.py
for level in 0 3; do
    echo "opt-level=$level"
    rustc --edition 2024 -C opt-level=$level --test src/lib.rs -o "$tmp/test"
    "$tmp/test"
    rustc --edition 2024 -C opt-level=$level --crate-type lib --crate-name response_buffers src/lib.rs -o "$tmp/libresponse_buffers.rlib"
    for ex in oracle pressure; do
        rustc --edition 2024 -C opt-level=$level --extern response_buffers="$tmp/libresponse_buffers.rlib" "examples/$ex.rs" -o "$tmp/$ex"
        "$tmp/$ex"
    done
    if [ "$(uname -s)" = Linux ]; then
        cc -std=c11 -Wall -Wextra -Werror -O$level examples/windows.c -lnghttp2 -o "$tmp/windows"
        "$tmp/windows"
    fi
done
