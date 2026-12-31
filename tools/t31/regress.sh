set -eo pipefail
source ~/.cargo/env
d=target/t31/raw/regression
mkdir -p "$d"
cargo fmt --all --check >"$d/fmt" 2>&1
cargo clippy --workspace --locked --all-targets --all-features -- -D warnings >"$d/clippy" 2>&1
cargo test --locked --release -p nos-router --test prefix28 -- --nocapture >"$d/prefix" 2>&1
cargo test --locked -p nos-route --lib incremental_replay -- --nocapture >"$d/replay" 2>&1
cargo test --locked -p nos-forwarding --lib >"$d/forwarding" 2>&1
for step in build check regression;do scripts/t27.sh "$step" "$d";done
echo PASS >"$d/result"
