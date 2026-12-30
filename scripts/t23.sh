#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=${2:-target/verification/t23}
mkdir -p "$out"
case "$1" in
 baseline)
    cargo build --release --locked -p nos-platform
    rustc -O --edition 2024 tools/t23/standalone.rs --extern nos_platform=target/release/libnos_platform.rlib \
      $(find target/release/build -name '*.rlib' -printf '-Ldependency=%h\n' | sort -u) \
      -Ldependency=target/release/deps -o target/t23-legacy
    target/t23-legacy >"$out/legacy.csv"
    ;;
 check)
    cargo test --locked --release -p nos-platform --lib config::tables -- --nocapture | tee "$out/tests.log"
    cargo test --locked -p nos-platform --doc config::tables | tee "$out/doc.log"
    python3 scripts/check-workspace.py
    git diff --exit-code 4887f818 -- Cargo.toml Cargo.lock crates/platform/src/data crates/contract products crates/network crates/model crates/router crates/syscomp crates/platform/Cargo.toml crates/platform/src/config/persistence.rs
    ;;
 perf)
    cargo build --locked -p nos-platform --release --example t23
    bin=target/release/examples/t23
    { date -u; uname -a; nproc; rustc -Vv; sha256sum "$bin" crates/platform/src/config/tables.rs; } > "$out/host.log"
    "$bin" >"$out/perf.csv"
    for round in 0 1 2 3; do
      for backend in hash tree; do
        for n in 1000 10000 100000 1000000; do
          for k in 0 1 10 100 1000; do
            copies=$((200000/(k+1)))
            "$bin" "$n" "$backend" "$k" "$copies"
          done
        done
        for count in 1 4 16 32; do "$bin" 1000000 "$backend" 1000 "$count"; done
      done | sed "s/^/$round,/"
    done >"$out/memory.csv"
    ;;
 soak)
    cargo test --locked --release -p nos-platform --lib --no-run
    getconf CLK_TCK >"$out/clk-tck"
    pids=()
    for mode in current multi; do
      MODE=$mode SECONDS_PER_MODE=${SECONDS_PER_MODE:-600} timeout 680 cargo test --locked --release -p nos-platform --lib config::tables::tests::soak::stability -- --ignored --nocapture >"$out/$mode.log" 2>&1 &
      pids+=("$!")
    done
    for pid in "${pids[@]}"; do wait "$pid"; done
    ;;
 regression)
    ./scripts/verify.sh >"$out/verify.log" 2>&1
    sudo -n python3 -Bu scripts/m2_accept.py >"$out/topology.log" 2>&1
    sudo -n python3 -Bu scripts/t19-startup.py >"$out/startup.log" 2>&1
    ;;
 *) exit 2;;
esac
