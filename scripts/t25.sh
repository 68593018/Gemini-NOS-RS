#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || source "$HOME/.cargo/env"
out=${2:-target/verification/t25}
mkdir -p "$out"
testcmd=(cargo test --locked --release -p nos-platform --lib)
base=65b520b46460ae761715fa8d3c68af0aec776920
case "$1" in
 check)
 grep -nE "steal|reader: Reader|writers: Slots" crates/platform/src/config/tables.rs >"$out/boundary.log"
 scripts/t24.sh check "$out"
 python3 tools/t25/boundary.py >"$out/api.log"
 cargo run --locked --release -p nos-platform --example t25 >"$out/example.log"
 git diff --exit-code "$base" -- Cargo.toml Cargo.lock crates/platform/src/data crates/contract products crates/network crates/model crates/router crates/syscomp crates/platform/Cargo.toml crates/platform/src/config/mod.rs
 bash tools/t26/legacy.sh "$base"
 ;;
 soak)
 "${testcmd[@]}" --no-run
 getconf CLK_TCK >"$out/clk-tck"
 pids=()
 for mode in current multi; do
 MODE=$mode SECONDS_PER_MODE=600 timeout 680 "${testcmd[@]}" ::endurance::endurance -- --ignored --nocapture >"$out/$mode.log" 2>&1 &
 pids+=("$!")
 done
 for pid in "${pids[@]}"; do wait "$pid"; done
 ;;
 perf)
 { uname -a; nproc; rustc -Vv; getconf CLK_TCK; } >"$out/host.log"
 "${testcmd[@]}" ::timing::matrix -- --ignored --nocapture --test-threads=1 >"$out/perf.log" 2>&1
 grep -o 'SUB,.*' "$out/perf.log" >"$out/perf.csv"
 for r in 0 1 2 3; do for count in 0 1 4 16 32; do for cap in 1024 65536; do
 COUNT=$count CAP=$cap "${testcmd[@]}" ::timing::memory -- --ignored --nocapture 2>>"$out/perf.log" | grep -o "MEM,.*" | sed "s/^/$r,/"
 done; done; done >"$out/memory.csv"
 python3 tools/t25/stats.py "$out"
 ;;
 latency)
 tmp=$(mktemp -d)
 trap 'rm -rf "$tmp"' EXIT
 git archive HEAD Cargo.toml Cargo.lock crates products tools | tar -xC "$tmp"
 cp tools/t25/latency.rs "$tmp/tools/t25/"
 echo '#[path = "../../../../../../tools/t25/latency.rs"]
mod latency;' >>"$tmp/crates/platform/src/config/tables/transaction/tests.rs"
 "${testcmd[@]}" --manifest-path "$tmp/Cargo.toml" ::latency::parked_latency -- --ignored --nocapture >"$out/latency.log" 2>&1
 grep -o 'LAT,.*' "$out/latency.log" >"$out/latency.csv"
 test "$(wc -l <"$out/latency.csv")" = 4
 ;;
 pair)
 tmp=$(mktemp -d)
 trap 'rm -rf "$tmp"' EXIT
 for rev in t22 t24 t25; do
 mkdir "$tmp/$rev"
 case $rev in
 t22) sha=4887f818e710be31f4c679721ca69f8b28353397;;
 t24) sha=$base;;
 t25) sha=HEAD;;
 esac
 git archive "$sha" Cargo.toml Cargo.lock crates products tools | tar -xC "$tmp/$rev"
 cp tools/t25/pair.rs "$tmp/$rev/crates/platform/examples/paired.rs"
 # Compile a second, identical Operational-only caller against all archives.
 # T22 has no ConfigTables and otherwise runs a different main function.
 cp tools/t25/pair.rs "$tmp/$rev/crates/platform/examples/isolated.rs"
 (cd "$tmp/$rev"
  cargo rustc --locked --release -p nos-platform --example paired -- --check-cfg 'cfg(t22,t24,t25)' --cfg "$rev"
  cargo rustc --locked --release -p nos-platform --example isolated -- --check-cfg 'cfg(t22)' --cfg t22
 )
 done
 for r in 0 1 2 3; do
 order="t22 t24 t25"
 if ((r%2));then order="t25 t24 t22";fi
 for rev in $order; do
 "$tmp/$rev/target/release/examples/paired" | sed "s/^/$r,$rev,/"
 done
 done >"$out/pair.csv"
 for r in 0 1 2 3; do
 order="t22 t24 t25"
 if ((r%2));then order="t25 t24 t22";fi
 for rev in $order; do
 "$tmp/$rev/target/release/examples/isolated" | sed "s/^/$r,$rev,/" | sed 's/operational/isolated/'
 done
 done >"$out/isolated.csv"
 test "$(wc -l <"$out/isolated.csv")" = 12
 if [[ -s "$out/perf.csv" ]]; then python3 tools/t25/stats.py "$out"; fi
 ;;
 regression)
 bash scripts/t22-regression.sh "$out/history"
 scripts/t23.sh check "$out/t23"
 scripts/t23.sh perf "$out/t23"
 scripts/t24.sh perf "$out/t24"
 ;;
 all)
 for step in check perf latency pair soak regression verify; do
    "$0" "$step" "$out"
 done
 ;;
 verify) python3 tools/t25/verify.py "$out";;
 *) exit 2;;
esac
