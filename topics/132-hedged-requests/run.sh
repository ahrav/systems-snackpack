#!/bin/sh
set -eu
cd "$(dirname "$0")"
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT
uname -smr >&2
rustc --version >&2
python3 --version >&2
rustc --edition=2024 -O --test src/lib.rs -o "$build/tests"
"$build/tests" >&2
rustc --edition=2024 --crate-name topic132_hedged_requests --crate-type rlib src/lib.rs -o "$build/libtopic132_hedged_requests.rlib"
rustdoc --edition=2024 --crate-name topic132_hedged_requests --test src/lib.rs --extern topic132_hedged_requests="$build/libtopic132_hedged_requests.rlib" >&2
# Four fresh processes per policy/workload. Balance position and predecessor.
first=yes
for block in 1 2 3 4; do
    case "$block" in
        1) policies='single immediate delay8-lag12 delay8';;
        2) policies='immediate delay8 single delay8-lag12';;
        3) policies='delay8 delay8-lag12 immediate single';;
        4) policies='delay8-lag12 single delay8 immediate';;
    esac
    case "$block" in
        1|3) workloads='independent shared';;
        *) workloads='shared independent';;
    esac
    for joint in $workloads; do
        for policy in $policies; do
            python3 replay.py "$joint" "$policy" "$block" > "$build/cell.csv"
            if [ "$first" = yes ]; then
                cat "$build/cell.csv"
                first=no
            else
                tail -n +2 "$build/cell.csv"
            fi
        done
    done
done
