#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source "$HOME/.cargo/env" 2>/dev/null || command -v cargo
cargo build --release --locked -p nos-management --features client --bin nos-cli
cargo build --release --locked -p nos-management --features interface,route,forwarding --example management-check
uname -a
date -u
getconf CLK_TCK
sudo -n python3 -Bu scripts/management-test.py "${1:-functional}" "$PWD/target/release/examples/management-check" "$PWD/target/release/nos-cli"
