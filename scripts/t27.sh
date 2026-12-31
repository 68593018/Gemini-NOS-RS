#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || source "$HOME/.cargo/env"
out=$(realpath -m "${2:-target/verification/t27}")
mkdir -p "$out"
base=4bd5b0797968bd09ee82f116057e8ffe3bcb17b5
lab() {
    sudo -n env PYTHONPATH="$PWD/scripts" python3 -Bu "tools/t27/$1.py" "${@:2}"
}
case ${1:-all} in
 baseline)
    mkdir -p "$out/before"
    bash tools/t27/baseline.sh "$out/before" > "$out/baseline.log" 2>&1
    ;;
 build)
    cargo build --locked --release -p nos-router --bin nos-router --example model27
    cargo build --locked --release -p nos-management --features interface,route --bin nos-startup-convert
    cargo build --locked --release -p nos-management --features client --bin nos-cli
    cargo tree --locked -p nos-router > "$out/tree"
    find crates products -path '*/src/*.rs' -print0 | sort -z | xargs -0 wc -l > "$out/lines"
    { git rev-parse HEAD; uname -a; nproc; rustc -Vv; sha256sum target/release/nos-{cli,router,startup-convert}; } > "$out/host"
    ;;
 check)
    git merge-base --is-ancestor "$base" HEAD
    git diff --exit-code "$base" -- crates/contract crates/platform/src/data
    python3 scripts/check-lock.py "$base"
    python3 scripts/check-workspace.py > "$out/workspace"
    python3 tools/t27/conversion.py > "$out/conversion.log" 2>&1
    cargo test --locked --release -p nos-platform --lib config::tables -- --nocapture > "$out/tables.log" 2>&1
    cargo test --locked --release -p nos-platform --test history --test config --test config_dataflow > "$out/public.log" 2>&1
    cargo test --locked -p nos-management --features server --lib > "$out/shutdown.log" 2>&1
    cargo test --locked --release -p nos-router --test config27 -- --ignored --nocapture > "$out/complexity.log" 2>&1
    lab product > "$out/product.log" 2>&1
    python3 tools/t25/boundary.py > "$out/api.log"
    ;;
 perf)
    for n in 1000 10000 100000 1000000; do
        target/release/examples/model27 "$n" > "$out/model-$n.csv"
    done
    lab lab > "$out/lab.log" 2>&1
    lab sessions > "$out/sessions.log" 2>&1
    ;;
 trace-build)
    python3 tools/t27/trace.py target/trace27 > "$out/trace-build.log" 2>&1
    ;;
 trace)
    sudo -n env PYTHONPATH="$PWD/scripts" TRACE27="$PWD/target/trace27/nos-router" python3 -Bu tools/t27/lab.py > "$out/trace.log" 2>&1
    ;;
 pair) bash tools/t27/pair.sh "$out" > "$out/paired-build.log" 2>&1;;
 topology)
    for i in 1 2 3 4 5; do
        sudo -n python3 -Bu scripts/m2_accept.py > "$out/m2-$i.log" 2>&1
    done
    ;;
 soak)
    pids=()
    for mode in current 2; do
        lab soak "$mode" "${3:-1800}" > "$out/soak-$mode.log" 2>&1 &
        pids+=("$!")
    done
    result=0
    for pid in "${pids[@]}"; do wait "$pid" || result=1; done
    exit "$result"
    ;;
 legacy-soak)
    nice -n 15 scripts/t26.sh legacy-soak "$out" >"$out/legacy-soak.log" 2>&1 &
    pid=$!
    nice -n 12 scripts/t26.sh soak "$out/t26" >"$out/soak-t26.log" 2>&1
    wait "$pid"
    ;;
 regression)
    bash scripts/t22-regression.sh "$out/history" >"$out/history-build.log" 2>&1
    ;;
 legacy-perf)
    for t in 23 24 25 26; do scripts/t$t.sh perf "$out/t$t"; done
    scripts/t25.sh pair "$out/t25"
    scripts/t25.sh latency "$out/t25"
    scripts/t26.sh pair "$out/t26"
    ;;
 ci)
    git ls-remote origin refs/heads/{main,rs-t26} > "$out/refs"
    git merge-base --is-ancestor 6825b00 "$base"
    python3 tools/t23/ci.py 52695915869 rs-t26 "$base" > "$out/base.json"
    python3 tools/t23/ci.py 52706156443 main "$base" > "$out/main.json"
    python3 tools/t23/ci.py "${3:?run ID}" rs-t27 "${4:-$(git rev-parse HEAD)}" > "$out/final.json"
    ;;
 verify) python3 tools/t27/verify.py "$out";;
 all)
    for step in baseline build check topology soak legacy-soak regression trace-build perf trace pair legacy-perf;do "$0" "$step" "$out";done
    if [[ -n ${3:-} ]];then "$0" ci "$out" "$3";fi
    "$0" verify "$out"
    ;;
 *) exit 2;;
esac
