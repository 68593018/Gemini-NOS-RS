#!/usr/bin/env bash
set -euo pipefail
git rev-parse HEAD
rustc -Vv
for i in $(seq 1 20); do
    printf 'round %d ' "$i"
    date -u
    timeout 120 cargo test --locked --release --lib --test subscription --test registration
done
