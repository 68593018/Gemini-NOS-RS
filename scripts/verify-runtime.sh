#!/usr/bin/env bash
# Linux, passwordless sudo for the same disposable namespace lab as verify-perf.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || source "$HOME/.cargo/env"
mkdir -p target/verification
out=$(mktemp -d target/verification/runtime-XXXXXXXX)
echo "$out"
cargo build --locked --release -p nos-router
cargo build --locked --release -p nos-management --features client --bin nos-cli
{
    date -u
    git rev-parse HEAD
    git status -sb
    rustc -Vv
    sha256sum target/release/nos-{router,cli} scripts/runtime*.py Cargo.lock
    uname -a
    lscpu
    taskset -pc $$
    cat /proc/self/cgroup
    cg=/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup | head -1)
    while [[ $cg == /sys/fs/cgroup/* ]]; do
        if [[ -f $cg/cpu.max ]]; then echo "$cg"; cat "$cg/cpu.max"; fi
        cg=$(dirname "$cg")
    done
} >"$out/environment.log"
modes=(current 1 2 4 auto)
case ${1:-smoke} in
    smoke)
        for m in "${modes[@]}"; do
            sudo -n python3 -Bu scripts/runtime_lab.py smoke "$m"
        done >"$out/smoke.log" 2>&1 ;;
    performance)
        cargo build --locked --release -p nos-platform --example core-bench --features bench-metrics
        mkdir -p target/perf-bin/T15/bench-metrics
        cp target/release/examples/core-bench target/perf-bin/T15/bench-metrics/
        python3 -B scripts/perf_memory.py core quick >"$out/core.log" 2>&1
        for trial in 0 1 2; do
            for i in 0 1 2 3 4; do
                m=${modes[$(((i+2*trial)%5))]}
                echo "trial=$trial mode=$m"
                {
                    date -u
                    cat /proc/loadavg
                    sudo -n python3 -Bu scripts/runtime_lab.py performance "$m"
                    cat /proc/loadavg
                } >"$out/perf-$m-$trial.log" 2>&1
            done
        done
        python3 -B scripts/runtime_stats.py "$out" ;;
    network)
        sudo -n python3 -Bu scripts/runtime_lab.py network 2 >"$out/network.log" 2>&1 ;;
    parallel)
        sudo -n python3 -Bu scripts/runtime_parallel.py >"$out/parallel.log" 2>&1 ;;
    lifecycle)
        for m in "${modes[@]}"; do
            sudo -n python3 -Bu scripts/runtime_lifecycle.py "$m" 100 >"$out/life$m.log" 2>&1
        done ;;
    soak)
        sudo -n python3 -Bu scripts/runtime_lab.py soak 2 100 >"$out/soak2.log" 2>&1 &
        pid=$!
        status=0
        sudo -n python3 -Bu scripts/runtime_lab.py soak auto 1000 >"$out/soakauto.log" 2>&1 || status=1
        wait "$pid" || status=1
        exit "$status" ;;
    *) echo "usage: $0 smoke|performance|network|parallel|lifecycle|soak" >&2; exit 2 ;;
esac
