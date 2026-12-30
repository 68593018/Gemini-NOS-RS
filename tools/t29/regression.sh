#!/usr/bin/env bash
set -euo pipefail
source ~/.cargo/env
d=${OUT:-target/verification/t29}/regression
mkdir -p "$d"
cargo fmt --all --check >"$d/fmt" 2>&1
cargo clippy --workspace --locked --all-targets --all-features -- -D warnings >"$d/clippy" 2>&1
cargo test --locked --release -p nos-router --test prefix28 -- --nocapture >"$d/prefix" 2>&1
cargo test --locked -p nos-route --lib incremental_replay -- --nocapture >"$d/../replay.log" 2>&1
diff <(grep -E '^(SEED|EVENT|PASS)' "$d/../full-replay.log") <(grep -E '^(SEED|EVENT|PASS)' "$d/../replay.log")
for phase in build check regression;do scripts/t27.sh "$phase" "$d";done
echo PASS >"$d/result"
