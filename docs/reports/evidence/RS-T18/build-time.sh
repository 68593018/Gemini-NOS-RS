source ~/.cargo/env
set -ex
for side in before after; do
(
if [[ $side = before ]]; then cd /tmp/t16; fi
export CARGO_TARGET_DIR=$(mktemp -d)
if [[ $side = before ]]; then cpu=0; else cpu=1; fi
taskset -pc "$cpu" "$BASHPID"
export CARGO_BUILD_JOBS=1
date -u
git rev-parse HEAD
time cargo build --workspace --all-features --release --locked
time cargo build --workspace --all-features --release --locked
touch products/router/src/main.rs
time cargo build --workspace --all-features --release --locked
stat -c '%s %n' "$CARGO_TARGET_DIR"/release/nos-{cli,router}
) >/tmp/e/$side/controlled.log 2>&1 &
done
wait
