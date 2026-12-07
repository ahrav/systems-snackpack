#!/bin/sh
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
uname -sm
rustc --version
rustc --edition 2024 --test src/main.rs -o "$tmp/test"
"$tmp/test"
rustc --edition 2024 src/main.rs -o "$tmp/model"
if [ "$(uname -s)" = Linux ]; then
    getconf GNU_LIBC_VERSION
    cc -O2 -Wall -Wextra -Werror search.c -lresolv -o "$tmp/search"
    python3 -I trace.py "$tmp"
else
    echo 'Model only. The wire test requires Linux with glibc.'
    "$tmp/model"
fi
