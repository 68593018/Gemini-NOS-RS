#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d target/stress-XXXXXX)
git archive b58468c Cargo.lock Cargo.toml crates tools | tar -C "$work" -xf -
mkdir -p "$work/crates/platform/examples"
cp "$(dirname "$0")/stress.rs" "$work/crates/platform/examples/"
export CARGO_TARGET_DIR="$PWD/target/stress-build"
cargo build --manifest-path "$work/Cargo.toml" --locked --release --example stress
for trial in 1 2; do
    date -u
    echo "trial=$trial"
    /usr/bin/time -v timeout 100 "$CARGO_TARGET_DIR/release/examples/stress"
done
