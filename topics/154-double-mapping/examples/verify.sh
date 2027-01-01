#!/bin/sh
set -eu
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
uname -smr
rustc -V
cc --version | head -1
getconf PAGESIZE || getconf PAGE_SIZE
if [ "$(uname)" = Linux ]; then
  lscpu | grep -Ei 'model name|architecture|vendor id|^model:|cpu part' || true
  grep Cpus_allowed_list /proc/self/status
else
  system_profiler SPHardwareDataType | grep "Chip:" || uname -m
  sw_vers
fi
for level in 0 3; do
  echo "opt=$level"
  rustc --edition 2024 -C opt-level=$level --test src/lib.rs -o "$d/test"
  "$d/test"
  for x in wrap input; do
    cc -std=c11 -O$level -Wall -Wextra -Werror "examples/$x.c" -o "$d/$x"
    "$d/$x"
  done
done
if [ "${1:-}" = bench ]; then
  python3 examples/bench.py "$d/input"
fi
