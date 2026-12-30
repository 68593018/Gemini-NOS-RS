#!/usr/bin/env bash
set -euo pipefail
source "$HOME/.cargo/env"
out=${OUT:-target/verification/t29}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive HEAD Cargo.toml Cargo.lock crates products tools | tar xC "$tmp"
mkdir -p "$tmp/crates/model/router/route/examples"
cp tools/t29/index_cost.rs "$tmp/crates/model/router/route/examples/"
cargo build --manifest-path "$tmp/Cargo.toml" --locked --release -p nos-model-route --example index_cost

{
    echo 'round,n,before_kib,after_kib,delta_kib'
    for round in 0 1 2 3 4 5;do
        for n in 1000 10000 100000 1000000;do
            value=$("$tmp/target/release/examples/index_cost" "$n")
            echo "$round,$value"
        done
    done
} >"$out/index_cost.csv"
