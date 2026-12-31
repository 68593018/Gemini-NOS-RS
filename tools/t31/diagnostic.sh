set -eo pipefail
source ~/.cargo/env

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for tag in ${@:-B A};do
 rev=HEAD
 if [[ $tag == A ]];then rev=53344841;fi
 git archive "$rev" Cargo.toml Cargo.lock products crates tools |tar xC "$tmp"
 touch "$tmp/crates/platform/src/linux/interface.rs"
 mkdir -p "$tmp/tools/t31" target/t31/"$tag"-trace
 cp tools/interface-check.rs "$tmp/tools/"
 cp tools/t31/bench.rs "$tmp/tools/t31/"
 python3 tools/t30/r2/trace.py "$tmp"
 python3 tools/t31/trace.py "$tmp" "$tag"
 (cd "$tmp"; cargo build --release --locked -p nos-router --bin nos-router; cargo build --release --locked -p nos-interface --example interface-check)
 cp "$tmp"/target/release/{nos-router,examples/interface-check} target/t31/"$tag"-trace/
done
