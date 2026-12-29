#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo -V
rustc -Vv
uname -a
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets -- -D warnings
timeout 180 cargo test --locked --offline --workspace
cargo build --locked --offline --release -p lab-edge -p lab-full -p lab-measure
cmp edge/build.rs full/build.rs
cmp edge/src/main.rs full/src/main.rs
# Resolution only, including the opposite cfg. No cross-execution claim.
for target in aarch64-unknown-linux-gnu x86_64-unknown-linux-gnu x86_64-pc-windows-gnu; do
    echo "Cargo graph $target"
    for product in lab-edge lab-full; do
        graph=$(cargo tree -p "$product" --edges normal --depth 1 --locked --offline --target "$target")
        echo "$graph"
        case "$target/$product" in
            *linux-gnu/lab-full|*windows-gnu/lab-edge) [[ $graph == *lab-view* ]] ;;
            *) [[ $graph != *lab-view* ]] ;;
        esac
    done
done
echo 'PASS workspace'
