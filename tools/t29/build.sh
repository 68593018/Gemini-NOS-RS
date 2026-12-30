#!/usr/bin/env bash
set -euo pipefail
source "$HOME/.cargo/env"
tag=$1
sha=$(git rev-parse "$2")
base=$(realpath "$(dirname "$0")")
bin="$PWD/target/t29"
mkdir -p "$bin/$tag" "$bin/$tag-trace"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive "$sha" Cargo.toml Cargo.lock crates products tools |tar xC "$tmp"
cp "$base/scale.rs" "$tmp/tools/route-scale.rs"
echo "$sha"
rustc -Vv
uname -a
cd "$tmp"
cargo build --locked --release -p nos-router --bin nos-router
cp target/release/nos-router "$bin/$tag/"
python3 "$base/probe.py" "$tmp" "$tag"
cargo build --locked --release -p nos-router --bin nos-router
cargo build --locked --release -p nos-route --example route-scale
cp target/release/nos-router "$bin/$tag-trace/"
cp target/release/examples/route-scale "$bin/$tag-scale"
sha256sum "$bin/$tag/nos-router" "$bin/$tag-trace/nos-router" "$bin/$tag-scale"
