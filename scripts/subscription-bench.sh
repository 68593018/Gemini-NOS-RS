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
    # Use the revision's workspace and dependencies, even for pre-M2 commits.
    paths=(Cargo.lock Cargo.toml crates)
    if git cat-file -e "$ref:products" 2>/dev/null; then paths+=(products); fi
    git archive "$ref" "${paths[@]}" | tar -x -C "$src"
    manifest="$src/crates/platform/Cargo.toml"
    if ! grep -q '^name = "subscription-bench"$' "$manifest"; then
        # RS-T6.1 predates this driver.
        printf '\n[[example]]\nname = "subscription-bench"\npath = "../../tools/subscription/main.rs"\n' >>"$manifest"
    fi
    cp -r tools "$src/"
    # Archived sources carry old mtimes. Never share build outputs across revisions.
    export CARGO_TARGET_DIR="$PWD/$src/target"
    for variant in standard diagnostic; do
        flags=()
        if [[ $variant == diagnostic ]]; then flags=(--features bench-profile); fi
        cargo build -p nos-platform --manifest-path "$src/Cargo.toml" --locked --release --example subscription-bench "${flags[@]}"
        cp "$CARGO_TARGET_DIR/release/examples/subscription-bench" "$src/$variant"
    done
    python3 scripts/subscription-bench.py "$src" "$out" "$@"
    date -u
} 2>&1 | tee "$out/run.log"
