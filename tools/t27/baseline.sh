#!/usr/bin/env bash
set -euo pipefail
command -v cargo >/dev/null || source "$HOME/.cargo/env"
root=$(cd "$(dirname "$0")" && pwd)
out=$(realpath "$1")
old=$(mktemp -d)
trap 'rm -rf "$old"' EXIT
git archive 4bd5b0797968bd09ee82f116057e8ffe3bcb17b5 | tar -xC "$old"
cp "$root/legacy.rs" "$old/products/router/examples-legacy.rs"
cd "$old"
export CARGO_INCREMENTAL=0
cargo tree --locked -p nos-router > "$out/tree"
find crates products -path '*/src/*.rs' -print0 | sort -z | xargs -0 wc -l > "$out/lines"
printf '\n[[example]]\nname="legacy27"\npath="examples-legacy.rs"\n' >>products/router/Cargo.toml
cargo build --release --locked -p nos-router --bin nos-router --example legacy27
cargo build --release --locked -p nos-management --features client --bin nos-cli
{ uname -a; rustc -Vv; nproc; wc -c target/release/nos-{router,cli}; sha256sum target/release/nos-{router,cli}; } > "$out/host"
sudo -n python3 -Bu scripts/m2_accept.py > "$out/topology.log" 2>&1
/usr/bin/time -v target/release/examples/legacy27 > "$out/model.csv" 2>"$out/resources"
cp "$root/lab.py" scripts/t27-lab.py
sudo -n python3 -Bu scripts/t27-lab.py > "$out/lab.log" 2>&1
