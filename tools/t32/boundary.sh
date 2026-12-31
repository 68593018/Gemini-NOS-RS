#!/usr/bin/env bash
set -euo pipefail
base=da47470e84a6c223327edf0d2ecb2dd1488f4cf7
git rev-parse main HEAD
git merge-base --is-ancestor "$base" HEAD
git log --oneline "$base"..HEAD
git diff --exit-code "$base" -- crates/{contract,model,platform} products crates/syscomp/management/src/{session,transport,running}.rs
git diff "$base" -- crates/{network/interface,router/{route,forwarding}}/src/lib.rs
git diff --name-status "$base" -- crates products
python3 scripts/check-workspace.py
python3 scripts/check-lock.py "$base"
cargo tree --locked -p nos-cli-spec
if grep -ERn 'RibTable|FibTable|InterfaceTable|ReadHandle|WriteHandle|nos_platform::data' crates/syscomp/{cli/src,management/src/cli};then exit 1;fi
echo PASS
