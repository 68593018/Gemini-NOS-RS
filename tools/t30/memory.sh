#!/usr/bin/env bash
set -euo pipefail
source "$HOME/.cargo/env"
src=$(realpath "$(dirname "$0")")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive 7eee16ea89664bde3ec6beea6252bd94f951bf63 Cargo.toml Cargo.lock crates products tools | tar xC "$tmp"
cp "$src/memory.rs" "$tmp/crates/router/forwarding/src/"
echo '#[cfg(test)] mod memory;' >> "$tmp/crates/router/forwarding/src/lib.rs"
cd "$tmp"
cargo test --release --locked -p nos-forwarding --lib t30_memory -- --nocapture
