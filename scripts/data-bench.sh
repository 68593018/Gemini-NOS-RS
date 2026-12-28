#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null; then source "$HOME/.cargo/env"; fi
mkdir -p target/data-bench
out=$(mktemp -d "target/data-bench/$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")
echo "$out"
{
    date -u
    git rev-parse HEAD
    git status --short --branch
    uname -a
    cat /etc/os-release
    lscpu
    free -b
    rustc -Vv
    cargo -V
    python3 --version
    cargo build -p nos-platform --release --locked --example data-bench --features bench-metrics
    timeout 600s python3 scripts/data-bench.py "$out"
} 2>&1 | tee "$out/run.log"
