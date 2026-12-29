#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || source "$HOME/.cargo/env"
profile=quick
only=
compare=
while (($#)); do
    case $1 in
        --profile) profile=$2 ;;
        --only) only=$2 ;;
        --compare) compare=$2 ;;
        *) echo "usage: $0 --profile quick|standard|extended [--only case,...] [--compare directory]" >&2; exit 2 ;;
    esac
    shift 2
done
cases=core,route,interface,product,management,config,failure,lifecycle
case $profile in
    quick) ;;
    standard) cases+=,trace,boundary,backlog,runtime,namespace,traffic,outage ;;
    extended) cases+=,trace,boundary,backlog,runtime,namespace,traffic,outage,forwarding,instances,soak ;;
    *) exit 2 ;;
esac
IFS=, read -ra names <<< "${only:-$cases}"
mkdir -p target/verification
out=$(mktemp -d target/verification/perf-XXXXXXXX)
echo "$out"
export PYTHONDONTWRITEBYTECODE=1
exec > >(tee "$out/run.log") 2>&1
environment() {
    date -u
    uname -a
    lscpu
    free -b
    taskset -pc $$
    cat /proc/self/cgroup /proc/loadavg
    local cg="/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup | head -1)"
    while [[ "$cg" == /sys/fs/cgroup/* ]]; do
        for file in "$cg"/{cpu.max,memory.max,cpu.stat}; do
            if [[ -f "$file" ]]; then echo "$file"; cat "$file"; fi
        done
        cg=$(dirname "$cg")
    done
    ps -eo comm,pcpu --sort=-pcpu | head -12 || true
}
echo "$profile ${names[*]}"
environment
rustc -Vv
cargo -V
git rev-parse HEAD
git status -sb
sha256sum scripts/perf* scripts/verify-perf.sh tools/route-scale.rs Cargo.lock
cargo tree -p nos-router --locked -i tokio
echo "RUSTFLAGS=${RUSTFLAGS:-} CARGO_PROFILE_RELEASE_OPT_LEVEL=${CARGO_PROFILE_RELEASE_OPT_LEVEL:-3}"
set -x
cargo build --release --locked -p nos-router
cargo build --release --locked -p nos-management --features client --bin nos-cli
flags=",${only:-$cases},"
if [[ $flags == *,core,* ]]; then
    if [[ $profile == quick ]]; then
        cargo build --release --locked -p nos-platform --example core-bench --features bench-metrics
        mkdir -p target/perf-bin/T15/bench-metrics
        cp target/release/examples/core-bench target/perf-bin/T15/bench-metrics/
    else
        python3 scripts/perf_build.py core
    fi
fi
if [[ $flags == *,route,* ]]; then
    cargo build --release --locked -p nos-network --features route --example route-scale
fi
if [[ $flags == *,trace,* || ( $profile != quick && ( $flags == *,interface,* || $flags == *,route,* ) ) ]]; then
    python3 scripts/perf_build.py trace
fi
if [[ $flags == *,runtime,* || $flags == *,namespace,* || $flags == *,instances,* ]]; then python3 scripts/perf_build.py runtime; fi
if [[ $flags == *,boundary,* ]]; then python3 scripts/perf_boundary.py; fi
set +x
sha256sum target/release/nos-{router,cli}
if [[ -d target/perf-bin ]]; then find target/perf-bin -path '*/build' -prune -o -type f -exec sha256sum {} +; fi
status=0
for name in "${names[@]}"; do
    case "$name" in
        core) id=01 ;;
        interface|backlog) id=02 ;;
        route) id=03 ;;
        trace|failure|forwarding) id=04 ;;
        management|boundary) id=05 ;;
        config) id=06 ;;
        product) id=07 ;;
        namespace|runtime) id=08 ;;
        traffic|outage) id=09 ;;
        instances) id=10 ;;
        soak|lifecycle) id=11 ;;
        *) echo "unknown case $name"; exit 2 ;;
    esac
    mkdir -p "$out/PERF-$id"
    log="$out/PERF-$id/$name.log"
    date -u
    cat /proc/loadavg
    echo "Running $name in $log"
    case "$name" in
        core|route) cmd=(python3 -u scripts/perf_memory.py "$name" "$profile") ;;
        forwarding) cmd=(scripts/forwarding-test.sh extended) ;;
        lifecycle) cmd=(scripts/verify-router.sh functional) ;;
        *) cmd=(sudo -n python3 -Bu scripts/perf_lab.py "$name" "$profile") ;;
    esac
    if "${cmd[@]}" >"$log" 2>&1; then
        echo "completed $name"
    else
        echo "FAIL $name"
        tail -20 "$log" | cut -c1-300
        status=1
    fi
    if [[ $(stat -c%s "$log") -gt 250000 ]]; then gzip -n "$log"; fi
done
python3 scripts/perf_summary.py "$out" "$compare" || status=1
environment
exit "$status"
