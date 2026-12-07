#!/bin/sh
set -eu
cd "$(dirname "$0")"
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT
uname -smr
rustc --version
py=${PYTHON:-python3}
"$py" --version
rustc --edition=2024 -O --test src/main.rs -o "$build/tests"
"$build/tests"
rustc --edition=2024 -O src/main.rs -o "$build/quote"
"$build/quote"
"$py" oracle.py "$build/quote"
# Reverse policy and phase order in alternate blocks. Each invocation starts a fresh process.
for round in 1 2 3 4 5 6; do
  case "$round" in
    1|3|5) set -- wake poll; phases='0 2 4 6' ;;
    *) set -- poll wake; phases='6 4 2 0' ;;
  esac
  for policy do
    "$py" loopback.py "$policy" $phases
  done
done
