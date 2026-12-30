#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || source "$HOME/.cargo/env"
out=$(realpath -m "${2:-target/verification/t28}")
base=aa357ea622226428526f5c94fc42387854f57d43
mkdir -p "$out"
bin=target/t28
lab(){
    sudo -n env PYTHONPATH="$PWD/scripts" python3 -Bu tools/t28/lab.py "$@"
}
host(){
    date -u
    nproc
    free -k
    uptime
    ps -eo comm,pcpu --sort=-pcpu | head -12 || true
}
case ${1:?step} in
baseline)
    git merge-base --is-ancestor "$base" HEAD
    git diff --exit-code 4887f818 "$base" -- crates/contract crates/platform/src/data
    git rev-parse "$base" > "$out/baseline.sha"
    git grep -nE 'RibTable|FibTable|sort_by_key|apply_batch|\.resync\(' "$base" -- crates/router products/router/src "tools/*-check.rs" > "$out/before.txt"
    git diff --stat 8202a49 4887f818 -- crates/contract crates/platform/src/data >"$out/t21-t22"
    cargo build --locked --release -p nos-management --features client --bin nos-cli
    bash tools/t28/build.sh A "$base" "$out" >"$out/A.build" 2>&1
    lab diff A > "$out/A.diff" 2>&1
    for table in rib fib; do
        for n in 1000 10000 100000 1000000; do
            "$bin/A-storage" "$table" "$n" >"$out/A-$table-$n.csv"
        done
    done
    for n in 1000 10000;do lab A "$n" 0 >"$out/A-$n.log" 2>&1;done
    ;;
build)
    bash tools/t28/build.sh B HEAD "$out" >"$out/B.build" 2>&1
    ;;
check)
    git diff --exit-code "$base" -- Cargo.lock crates/{contract,network,platform/src/data,platform/src/config,syscomp} crates/router/{route/src/select.rs,forwarding/src/kernel.rs}
    python3 scripts/check-workspace.py >"$out/workspace"
    cargo test --locked --release -p nos-router --test prefix28 -- --nocapture >"$out/prefix.log" 2>&1
    cargo test --locked --release -p nos-platform --lib patricia -- --include-ignored --nocapture >"$out/patricia.log" 2>&1
    git grep -nE 'RibTable|FibTable|create_rib|create_fib|apply_batch|\.resync\(' -- crates/router products/router/src "tools/*-check.rs" > "$out/after.txt"
    lab diff B > "$out/B.diff" 2>&1
    python3 tools/t28/diff.py "$out" >"$out/comparison.log"
    ;;
regression)
    scripts/t27.sh build "$out/config"
    scripts/t27.sh check "$out/config"
    scripts/t27.sh regression "$out/config"
    ;;
soak)
    seconds=${3:-600}
    pids=()
    for mode in current 2; do
        timeout "$((seconds+180))" "$bin/B-storage" soak "$mode" "$seconds" >"$out/memory-$mode.log" 2>&1 &
        pids+=("$!")
        lab soak "$mode" "$seconds" >"$out/network-$mode.log" 2>&1 &
        pids+=("$!")
    done
    status=0
    for pid in "${pids[@]}";do wait "$pid" || status=1;done
    exit "$status"
    ;;
perf)
    mkdir -p "$out/perf"
    : > "$out/order"
    for trial in 0 1 2 3 4; do
        order="A B"
        if [[ $trial == 2 || $trial == 3 ]];then order="B A";fi
        host >>"$out/load.log"
        for tag in $order;do
            echo "$trial $tag" >>"$out/order"
            for table in rib fib;do
                for n in 1000 10000 100000 1000000;do
                    "$bin/$tag-storage" "$table" "$n" >"$out/perf/$tag-$table-$n-$trial.csv"
                done
            done
            for n in 1000 10000;do
                for variant in "$tag" "$tag-trace";do
                    lab "$variant" "$n" "$trial" >"$out/perf/$variant-$n-$trial.log" 2>&1
                done
            done
        done
        for table in rib fib;do
            for n in 1000 10000 100000 1000000;do
                "$bin/B-storage" "${table}_index" "$n" >"$out/perf/index-$table-$n-$trial.csv"
            done
        done
        "$bin/B-storage" concurrent >"$out/perf/concurrent-$trial.csv"
    done
    target/release/examples/model27 10000 >"$out/config/model-10000.csv"
    ;;
verify) python3 tools/t28/verify.py "$out";;
*) exit 2;;
esac
