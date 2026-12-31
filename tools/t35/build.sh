#!/bin/bash
set -euo pipefail
source ~/.cargo/env
d=$PWD/target/t35
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive 73e5bf5 Cargo.toml Cargo.lock products crates tools | tar xC "$tmp"
mkdir -p "$tmp/products/router/examples"
cp tools/t35/core.rs "$tmp/products/router/examples/core35.rs"
sed '/^    use std::sync::{/i\    let begin=Instant::now();let candidates=q.statics();println!("candidates ns={} count={}",begin.elapsed().as_nanos(),candidates.len());assert_eq!(candidates.len(),count);drop(candidates);' tools/t29/scale.rs >"$tmp/tools/route-scale.rs"
export CARGO_TARGET_DIR="$d/build"
cargo build --locked --release -p nos-platform --features bench-metrics --example core-bench
cargo build --manifest-path "$tmp/Cargo.toml" --locked --release -p nos-router --example core35 --example storage28
cargo build --manifest-path "$tmp/Cargo.toml" --locked --release -p nos-route --example route-scale
python3 tools/t30/r2/trace.py "$tmp"
python3 tools/t35/trace.py "$tmp"
cargo build --manifest-path "$tmp/Cargo.toml" --locked --release -p nos-router --bin nos-router
mkdir -p "$d/T"
cp "$d/build/release/nos-router" "$d/T/"
sha256sum "$d"/{A,B,T}/nos* "$d/build/release/examples/"{core35,route-scale,storage28}
