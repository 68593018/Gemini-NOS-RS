#!/usr/bin/env bash
# Run the identical test source against the original, unmodified selection rules.
set -euo pipefail
source "$HOME/.cargo/env"
out=$(realpath -m "${OUT:-target/verification/t29}")
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive aa117b2f0c52b0a2ae89e52ccdba64c823501813 crates products tools Cargo.lock Cargo.toml | tar xC "$tmp"
cp crates/router/route/src/differential.rs "$tmp/crates/router/route/src/"
echo '#[cfg(test)] mod differential;' >>"$tmp/crates/router/route/src/lib.rs"
cd "$tmp"
cargo test --locked -p nos-route --lib incremental_replay -- --nocapture >"$out/full-replay.log" 2>&1
