#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source "$HOME/.cargo/env" 2>/dev/null || command -v cargo
cargo build --release --locked -p nos-forwarding --example forwarding-check
uname -a
date -u
getconf CLK_TCK
sudo -n python3 -u scripts/forwarding-test.py "${1:-functional}" "$PWD/target/release/examples/forwarding-check"
if [[ ${1:-functional} == functional ]]; then
    runner="CARGO_TARGET_$(rustc -vV | sed -n 's/^host: //p' | tr '[:lower:]-' '[:upper:]_')_RUNNER"
    env "$runner=$PWD/scripts/forwarding-probe.sh" cargo test --locked -p nos-forwarding --lib kernel_lifecycle -- --ignored --nocapture
fi
if [[ ${1:-functional} == functional ]]; then
    bash tools/t30/r2/ack.sh
fi
