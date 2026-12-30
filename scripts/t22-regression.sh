#!/usr/bin/env bash
# Warm the four cargo caches before the historical test timeouts on busy two-core hosts.
set -euo pipefail
out=$(realpath -m "${1:-target/verification/t22}")
mkdir -p "$out"
old=$(mktemp -d)
trap 'rm -rf "$old"' EXIT
base=5b8bb7f74e5229e4d8202c670c6c89ee869c13f3
git archive "$base" Cargo.toml Cargo.lock crates products tools | tar -xC "$old"
(
 echo "$base"
 cd "$old"
 cargo build --locked --release --workspace --all-features
 sha256sum target/release/{nos-cli,nos-router}
) >"$out/old.log" 2>&1
T21_TRACE="$out" cargo test --locked -p nos-platform --lib --release patricia -- --include-ignored --nocapture >"$out/nodes.log" 2>&1
python3 scripts/t19-compile.py >"$out/compile.log" 2>&1
cargo test --locked -p nos-platform --lib faults -- --nocapture >"$out/faults.log" 2>&1
for profile in '' --release; do
 for features in '' --all-features; do
    cargo test --workspace --locked $profile $features --no-run
 done
done
bash scripts/t19-regression.sh "$out" "$old/target/release"
