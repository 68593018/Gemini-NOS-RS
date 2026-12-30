#!/usr/bin/env bash
set -euo pipefail
label=$1
sha=$2
out=$(realpath "$3")
bin="$PWD/target/t28"
mkdir -p "$bin/$label" "$bin/$label-trace"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git archive "$sha" Cargo.lock Cargo.toml crates products tools |tar -xC "$work"
if [[ "$label" == A ]];then
    mkdir -p "$work/tools/t28"
    cp tools/t28/{basic,hash}.rs "$work/tools/t28/"
    printf '\n[[example]]\nname="storage28"\npath="../../tools/t28/hash.rs"\n' >> "$work/products/router/Cargo.toml"
fi
(
    cd "$work"
    cargo build --locked --release -p nos-router --bin nos-router --example storage28
    cargo tree -e normal,build --locked -p nos-router | sed "s|$work|ROOT|g" > "$out/$label.tree"
    cp target/release/nos-router "$bin/$label/nos-router"
    cp target/release/examples/storage28 "$bin/$label-storage"
)
python3 tools/t28/trace.py "$work"
cargo build --manifest-path "$work/Cargo.toml" --release --locked -p nos-router --bin nos-router
cp "$work/target/release/nos-router" "$bin/$label-trace/nos-router"
{ git rev-parse "$sha"; rustc -Vv; uname -a; nproc; free -k; uptime; sha256sum "$bin/$label/nos-router" "$bin/$label-trace/nos-router" "$bin/$label-storage"; } > "$out/$label.host"
