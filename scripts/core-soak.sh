#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null; then source "$HOME/.cargo/env"; fi
mkdir -p target/core
out=$(mktemp -d target/core/P8-XXXXXX)
echo "$out"
seconds=${1:-600}
n=${2:-100000}
batch=${3:-256}
{
    date -u
    git rev-parse HEAD
    git status --short --branch
    uname -a
    lscpu
    free -b
    rustc -Vv
    cargo -V
    cargo build -p nos-platform --locked --release --features bench-metrics --example core-soak
    echo "seconds=$seconds n=$n batch=$batch"
    /usr/bin/time -v timeout "$((seconds+90))" target/release/examples/core-soak "$n" "$batch" "$seconds" | tee "$out/series.csv"
    date -u
} 2>&1 | tee "$out/run.log"
