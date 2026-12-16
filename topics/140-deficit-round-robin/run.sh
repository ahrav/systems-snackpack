#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p build
uname -a
rustc +1.93.1 --version
python3 - <<'PY'
import hashlib, pathlib, platform
print('HOST', platform.node(), platform.machine(), platform.platform())
for name in ('src/lib.rs', 'src/main.rs', 'check.py', 'measure.py', 'run.sh'):
    print(hashlib.sha256(pathlib.Path(name).read_bytes()).hexdigest(), name)
PY
rustc +1.93.1 --edition=2024 --crate-name deficit_round_robin --crate-type rlib -C opt-level=3 src/lib.rs -o build/libdeficit_round_robin.rlib
rustc +1.93.1 --edition=2024 -C opt-level=3 src/main.rs --extern deficit_round_robin=build/libdeficit_round_robin.rlib -o build/drr
rustc +1.93.1 --edition=2024 --test src/lib.rs -o build/tests
build/tests
rustdoc +1.93.1 --edition=2024 --test src/lib.rs --extern deficit_round_robin=build/libdeficit_round_robin.rlib
python3 check.py
python3 check.py build/drr
if [ "${1:-}" = measure ]; then
    python3 measure.py build/drr > measurements.jsonl
fi
