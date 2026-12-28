#!/usr/bin/env bash
# Usage: subscription-bench.sh <git revision> [--scenarios P1,P3 ...]
set -euo pipefail
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null; then source "$HOME/.cargo/env"; fi
ref=$(git rev-parse --verify "${1:-HEAD}^{commit}")
if (($#)); then shift; fi
mkdir -p target/subscription
out=$(mktemp -d "target/subscription/$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")
src=$(mktemp -d target/subscription/src-XXXXXX)
trap 'rm -rf "$src"' EXIT
echo "$out"
{
    date -u
    echo "platform=$ref driver=$(git rev-parse HEAD)"
    git status --short --branch
    printf 'args: %s\n' "$*"
    uname -a
    cat /etc/os-release
    lscpu
    free -b
    rustc -Vv
    cargo -V
    python3 --version
    git archive "$ref" Cargo.lock Cargo.toml crates/platform | tar -x -C "$src"
    # Always use the same benchmark source and manifest on both sides.
    cp crates/platform/Cargo.toml "$src/crates/platform/"
    cp -r tools "$src/"
    export CARGO_TARGET_DIR="$PWD/target/subscription/build"
    for variant in standard diagnostic; do
        flags=()
        if [[ $variant == diagnostic ]]; then flags=(--features bench-profile); fi
        cargo build --manifest-path "$src/Cargo.toml" --locked --release --example subscription-bench "${flags[@]}"
        cp "$CARGO_TARGET_DIR/release/examples/subscription-bench" "$src/$variant"
    done
    python3 scripts/subscription-bench.py "$src" "$out" "$@"
    date -u
} 2>&1 | tee "$out/run.log"
