#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-target/verification/t22}
mkdir -p "$out"
cargo build --locked --release -p nos-platform --example t20-soak
sha256sum target/release/examples/t20-soak crates/platform/examples/t20-soak.rs tools/t21/{key,soak}.rs crates/platform/src/data/*.rs >"$out/soak.sha256"
getconf CLK_TCK >"$out/clk-tck"
pids=()
for mode in current multi; do
    (date -u; timeout 1920 target/release/examples/t20-soak "$mode" 1800 prefix && date -u) >"$out/soak-$mode.log" 2>&1 &
    pids+=("$!")
done
status=0
for pid in "${pids[@]}"; do wait "$pid" || status=1; done
exit "$status"
