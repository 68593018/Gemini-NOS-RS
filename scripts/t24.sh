#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=${2:-target/verification/t24}
mkdir -p "$out"
testcmd=(cargo test --locked --release -p nos-platform --lib)
testname=config::tables::transaction::tests
case "$1" in
 check)
    "${testcmd[@]}" config::tables -- --nocapture >"$out/tests.log" 2>&1
    cargo test --locked -p nos-platform --doc >"$out/doc.log" 2>&1
    python3 scripts/check-workspace.py >"$out/edges.log"
    git diff --exit-code fdab5ba -- Cargo.toml Cargo.lock crates/platform/src/data crates/contract products crates/network crates/model crates/router crates/syscomp crates/platform/Cargo.toml crates/platform/src/config/mod.rs
    bash tools/t26/legacy.sh fdab5ba
    ;;
 perf)
    "${testcmd[@]}" "$testname::perf::measure" -- --ignored --nocapture --test-threads=1 >"$out/perf.log" 2>&1
    grep -o 'TX,.*' "$out/perf.log" >"$out/perf.csv"
    test "$(wc -l <"$out/perf.csv")" = 448
    ;;
 pair)
    # Compile both versions before timing. Keep the audited Cargo.lock and profile.
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    git archive fdab5ba Cargo.lock Cargo.toml crates products tools | tar -xC "$tmp"
    (cd "$tmp"; cargo build --locked --release -p nos-platform --example t23)
    cargo build --locked --release -p nos-platform --example t23
    old="$tmp/target/release/examples/t23"
    new=target/release/examples/t23
    for r in 0 1 2 3; do
        if (( r%2 )); then order="new old"; else order="old new"; fi
        for label in $order; do
            "${!label}" | sed "s/^/$r,$label,/"
        done
    done >"$out/pair.csv"
    ;;
 soak)
    "${testcmd[@]}" --no-run
    getconf CLK_TCK >"$out/clk-tck"
    pids=()
    for mode in current multi; do
        MODE=$mode SECONDS_PER_MODE=${SECONDS_PER_MODE:-600} timeout 700 "${testcmd[@]}" "$testname::soak::stability" -- --ignored --nocapture >"$out/$mode.log" 2>&1 &
        pids+=("$!")
    done
    for pid in "${pids[@]}"; do wait "$pid"; done
    ;;
 regression)
    sudo -n python3 -Bu scripts/m2_accept.py >"$out/topology.log" 2>&1
    sudo -n python3 -Bu scripts/t19-startup.py >"$out/startup.log" 2>&1
    ;;
 *) exit 2;;
esac
