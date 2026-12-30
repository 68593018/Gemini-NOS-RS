#!/usr/bin/env bash
set -euo pipefail
source "$HOME/.cargo/env"
out=${1:?provide a new output directory}
mkdir -p "$out"
git diff --exit-code 7eee16ea -- crates products Cargo.lock Cargo.toml
cargo build --locked --release -p nos-router --bin nos-router -p nos-management --features nos-management/client --bin nos-cli
{ git rev-parse HEAD; uname -a; rustc -Vv; sha256sum target/release/nos-{cli,router}; } > "$out/env"
for i in {0..5}; do
    for n in 1000 10000; do
        f="$out/$n-$i.log"
        test ! -e "$f"
        sudo -n env PYTHONPATH="$PWD/scripts:$PWD/tools/t28" python3 -Bu -c 'import lab, sys
lab.select = lambda tag: None
lab.run("T29", int(sys.argv[1]), int(sys.argv[2]))' "$n" "$i" >"$f" 2>&1
    done
done
