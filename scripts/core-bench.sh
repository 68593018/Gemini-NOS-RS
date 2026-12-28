#!/usr/bin/env bash
# RS-T6.1: P1-P7, optional independent T4 replay. For P8 use core-soak.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null; then source "$HOME/.cargo/env"; fi
if [[ ${1:-} == --help ]]; then exec python3 scripts/core-bench.py --help; fi
mkdir -p target/core
out=$(mktemp -d "target/core/$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")
bin=$(mktemp -d target/core/bin-XXXXXX)
trap 'rm -rf "$bin"' EXIT
echo "$out"
{
    date -u
    git rev-parse HEAD
    git status --short --branch
    uname -a
    cat /etc/os-release
    lscpu
    free -b
    df -T "$out"
    rustc -Vv
    cargo -V
    python3 --version
    echo "args: $*"
    cat /proc/sys/kernel/perf_event_paranoid || true
    for event in cycles task-clock; do
        echo "perf stat -e $event true"
        perf stat -e "$event" true || echo "unavailable: $event"
    done
    for feature in bench-metrics bench-profile; do
        cargo build -p nos-platform --release --example core-bench --features "$feature" --locked
        cp target/release/examples/core-bench "$bin/$feature"
    done
    python3 scripts/core-bench.py "$out" "$bin" "$@"
    date -u
} 2>&1 | tee "$out/run.log"
