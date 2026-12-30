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
busy(){
    pgrep -x "cargo|cc1|cc1plus|rustc|clang|ld.lld|make|ninja" >/dev/null ||
          pgrep -f '^([^ ]*/)?(python3 .*lab[.]py|target/t28/B-storage) soak ' >/dev/null
}
idle_for_measurement(){
    while busy; do
        echo "waiting for builds or soak $(date -u)" >>"$out/load.log"
        sleep 10
    done
}
measure(){
    local file=$1
    shift
    local id
    while true;do
        idle_for_measurement
        date -u +"%FT%TZ ${file##*/}" >> "$out/measure.log"
        "$@" >"$file" 2>&1 &
        id=$!
        local overlap=0
        while kill -0 "$id" 2>/dev/null;do
            if busy; then overlap=1;fi
            sleep .25
        done
        wait "$id" || return 1
        if ((overlap==0));then break;fi
        mkdir -p "$out/overlap"
        mv "$file" "$out/overlap/$(date +%s)-${file##*/}"
    done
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
locks) python3 tools/t28/locks.py >"$out/locks.build" 2>&1;;
check)
    git diff --exit-code "$base" -- Cargo.lock crates/{contract,network,platform/src/data,platform/src/config,syscomp} crates/router/{route/src/select.rs,forwarding/src/kernel.rs}
    python3 scripts/check-workspace.py >"$out/workspace"
    cargo test --locked --release -p nos-router --test prefix28 -- --nocapture >"$out/prefix.log" 2>&1
    cargo test --locked --release -p nos-platform --lib patricia -- --include-ignored --nocapture >"$out/patricia.log" 2>&1
    git grep -nE 'RibTable|FibTable|create_rib|create_fib|apply_batch|\.resync\(' -- crates/router products/router/src "tools/*-check.rs" > "$out/after.txt"
    lab diff A > "$out/A.diff" 2>&1
    lab diff B > "$out/B.diff" 2>&1
    python3 tools/t28/diff.py "$out" >"$out/comparison.log"
    sudo -n env PYTHONPATH="$PWD/scripts" python3 -Bu tools/t28/carrier.py 5 >"$out/carrier.log" 2>&1
    ;;
changes)
    python3 tools/t28/changes.py HEAD >"$out/changes.build" 2>&1
    for tag in A B;do
        lab diff "$tag-changes" > "$out/$tag-changes.log" 2>&1
        grep "^OPS " "$out/$tag-changes.log" > "$out/$tag.ops"
    done
    python3 tools/t28/compare_ops.py "$out" >"$out/changes.log"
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
        nice -n 8 timeout "$((seconds+180))" "$bin/B-storage" soak "$mode" "$seconds" >"$out/memory-$mode.log" 2>&1 &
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
    : > "$out/measure.log"
    for trial in 0 1 2 3 4; do
        order="A B"
        if [[ $trial == 2 || $trial == 3 ]];then order="B A";fi

        for tag in $order;do
            idle_for_measurement
            host >>"$out/load.log"
            echo "$trial $tag" >>"$out/order"
            for table in rib fib;do
                for n in 1000 10000 100000 1000000;do
                    measure "$out/perf/$tag-$table-$n-$trial.csv" "$bin/$tag-storage" "$table" "$n"
                done
            done
            for n in 1000 10000;do
                for variant in "$tag" "$tag-trace";do
                    measure "$out/perf/$variant-$n-$trial.log" lab "$variant" "$n" "$trial"
                done
            done
        done
        for table in rib fib;do
            for n in 1000 10000 100000 1000000;do
                measure "$out/perf/index-$table-$n-$trial.csv" "$bin/B-storage" "${table}_index" "$n"
            done
        done
        idle_for_measurement
        measure "$out/perf/concurrent-$trial.csv" "$bin/B-storage" concurrent
        measure "$out/perf/locks-$trial.csv" "$bin/locks" concurrent
    done
    measure "$out/config/model-10000.csv" target/release/examples/model27 10000
    echo "PASS performance" >>"$out/measure.log"
    ;;
repeat)
    idle_for_measurement
    sudo -n env T28_REFERENCE=1 PYTHONPATH="$PWD/scripts" python3 -Bu tools/t28/lab.py A 10000 5 >"$out/reference.log" 2>&1
    mkdir -p "$out/repeat"
    for trial in 1 2 3 4; do
        order="B A"
        if [[ $trial == 2 || $trial == 3 ]];then order="A B";fi
        for tag in $order;do
            idle_for_measurement
            host >>"$out/repeat/load.log"
            measure "$out/repeat/$tag-10000-$trial.log" lab "$tag" 10000 "$trial"
        done
    done
    ;;
report)
    python3 tools/t28/report.py "$out" >"$out/performance.md"
    python3 tools/t28/stability.py "$out" >"$out/stability.md"
    cp "$out/performance.md" docs/reports/RS-T28-performance-report.md
    cp "$out/stability.md" docs/reports/RS-T28-stability-report.md
    ;;
ci)
    python3 tools/t23/ci.py "${3:?run id}" rs-t28 "${4:-$(git rev-parse HEAD)}" >"$out/code.json"
    ;;
verify) python3 tools/t28/verify.py "$out";;
*) exit 2;;
esac
