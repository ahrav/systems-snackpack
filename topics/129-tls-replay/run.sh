#!/bin/sh
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if [ "$(uname -s)" = Darwin ]; then
    ssl=$(brew --prefix openssl@3.5)
    export PATH="$ssl/bin:$PATH"
    export PKG_CONFIG_PATH="$ssl/lib/pkgconfig:${PKG_CONFIG_PATH:-}"
fi
uname -smr
rustc -V
cc --version | head -1
openssl version
pkg-config --modversion openssl
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -noenc \
    -subj /CN=localhost -addext subjectAltName=DNS:localhost -days 1 \
    -out "$tmp/cert" -keyout "$tmp/key"
cc -std=c11 -Wall -Wextra -Werror flight.c $(pkg-config --cflags --libs openssl) -o "$tmp/flight"
"$tmp/flight" "$tmp/cert" "$tmp/key"
rustc --edition=2024 -Dwarnings --test src/main.rs -o "$tmp/test"
"$tmp/test"
rustc --edition=2024 -Dwarnings src/main.rs -o "$tmp/model"
"$tmp/model"
python3 -E seats.py
