#!/usr/bin/env bash
set -eo pipefail
source ~/.cargo/env
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
src=$PWD/tools/t30/r2
out=$(realpath -m target/r2)
mkdir -p "$out/trace" "$out/memory"
git archive 0932b950804af4f487834e09104ebf1ce86b76f8 Cargo.toml Cargo.lock crates products tools | tar xC "$tmp"
cd "$tmp"
cp "$src/memory.rs" crates/router/forwarding/src/
echo '#[cfg(test)] mod memory;' >>crates/router/forwarding/src/lib.rs
cargo test --locked --release -p nos-forwarding --lib --no-run
cp "$(find target/release -type f -executable -name 'nos_forwarding-*' | head -1)" "$out/memory/tests"
python3 "$src/trace.py" "$tmp"
cargo build --locked --release -p nos-router --bin nos-router
cp target/release/nos-router "$out/trace/"
