#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null && [[ -f "$HOME/.cargo/env" ]]; then
    source "$HOME/.cargo/env"
fi

mkdir -p target/verification
log=$(mktemp "target/verification/$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX.log")
echo "Log: $log"

run() {
    printf '\n$ %s\n' "$*"
    if "$@"; then
        echo "PASS $*"
    else
        local status=$?
        echo "FAIL ($status) $*"
        return "$status"
    fi
}

{
    date -u
    uname -a
    if [[ -r /etc/os-release ]]; then grep '^PRETTY_NAME=' /etc/os-release; fi
    git rev-parse HEAD
    git status --short --branch
    rustc -Vv
    cargo -V
    cargo fmt --version
    cargo clippy --version
    run python3 scripts/check-workspace.py
    run cargo fmt --all -- --check
    run cargo check --workspace --all-targets --locked
    run cargo check -p nos-network --features forwarding --locked
    run cargo build -p nos-management --features client --bin nos-cli --locked
    for domain in server interface route forwarding; do
        run cargo test --locked -p nos-management --features "$domain" --lib
    done
    run cargo clippy --workspace --all-targets --locked -- -D warnings
    run cargo check --workspace --all-targets --all-features --locked
    run cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
    run timeout 180s cargo test --workspace --locked
    run cargo test --workspace --doc --locked
    run cargo build --locked -p nos-platform --features linux-access
    run cargo test --locked -p nos-platform --features linux-access
    run timeout 300s cargo test --workspace --all-features --locked
    run cargo build --workspace --release --locked
    run timeout 180s cargo test --workspace --release --locked
    run cargo build --workspace --all-features --release --locked
    run timeout 300s cargo test --workspace --all-features --release --locked
    run cargo doc --workspace --all-features --no-deps --locked
    run cargo run --locked --release -p nos-router -- --version
    run cargo doc --workspace --no-deps --locked
    run python3 scripts/check-linux.py "$log"
    echo "Verification complete"
} 2>&1 | tee "$log"
