#!/bin/sh
set -eu
uname -sm
rustc --version
python3 --version
cargo test -p resharding-cutover
cargo build -p resharding-cutover --release
python3 topics/141-resharding-cutover/experiment/oracle.py target/release/resharding-cutover
python3 topics/141-resharding-cutover/experiment/durable.py
