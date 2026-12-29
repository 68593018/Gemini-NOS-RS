#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source "$HOME/.cargo/env" 2>/dev/null || command -v cargo
mode=${1:-functional}
[[ "$mode" =~ ^(functional|stress|scale)$ ]]
mkdir -p target/verification
log=$(mktemp "target/verification/router-$mode-XXXXXX.log")
echo "Log: $log"
{
    date -u
    uname -a
    git rev-parse HEAD
    cargo build --release --locked -p nos-router
    cargo build --release --locked -p nos-management --features client --bin nos-cli
    stat -c '%n size=%s' target/release/{nos-router,nos-cli}
    sudo -n python3 -Bu scripts/verify_router.py "$mode"
} 2>&1 | tee "$log"
