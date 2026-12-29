#!/usr/bin/env bash
# Start in a clean checkout. Use the same toolchain for both Release builds.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-target/verification/t20}
mkdir -p "$out"
base=$(mktemp -d)
trap 'rm -rf "$base"' EXIT
unset CARGO_TARGET_DIR
git archive f49286d752faff85ad061a7ecd43b63389b1b2ec | tar -xC "$base"
(
    cd "$base"
    cargo build --release --locked -p nos-platform --example t19-generic
    cargo build --release --locked -p nos-router -p nos-management --features nos-management/client
    cargo test --workspace --all-features --locked
) >"$out/before.log" 2>&1
old="$base/target/release"
cp "$old/examples/t19-generic" "$old/"
python3 scripts/t19-compile.py >"$out/compile.log" 2>&1
cargo test --locked -p nos-platform --test btree --lib -- --nocapture >"$out/targeted.log" 2>&1
bash scripts/t19-regression.sh "$out" "$old"
cargo test --locked --release -p nos-platform --test btree --lib -- --nocapture >"$out/btree-release.log" 2>&1
cargo metadata --locked --no-deps --format-version 1 >"$out/metadata.json"
sha256sum "$old"/{t19-generic,nos-router,nos-cli} target/release/examples/t19-generic \
    target/release/nos-{cli,router} docs/reports/evidence/RS-T18/startup.bin "$out/startup-t18.bin" >"$out/compare.sha256"
bash scripts/t20-soak.sh "$out"
python3 scripts/t20-build.py
python3 scripts/t20-perf.py "$out" "$old"
python3 scripts/t20-recheck.py "$out" "$old" >"$out/repeat.log"
python3 scripts/t20-report.py "$out" perf >"$out/performance.md"
python3 scripts/t20-report.py "$out" soak >"$out/stability.md"
