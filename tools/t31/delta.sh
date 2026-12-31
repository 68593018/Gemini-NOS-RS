set -eo pipefail
source ~/.cargo/env
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for tag in A B; do
 rev=53344841
 if [[ $tag == B ]];then rev=4b839e3;fi
 git archive "$rev" Cargo.toml Cargo.lock products crates tools |tar xC "$tmp"
 touch "$tmp/crates/platform/src/linux/interface.rs"
 mkdir -p "$tmp/tools/t31"
 cp tools/interface-check.rs "$tmp/tools/"
 cp tools/t31/bench.rs "$tmp/tools/t31/"
 python3 tools/t31/delta.py "$tmp" "$tag"
 (cd "$tmp"; cargo build --release --locked -p nos-interface --example interface-check)
 cp "$tmp/target/release/examples/interface-check" "target/t31/$tag/delta"
done
for i in {0..5};do
 for n in 10 100 500 1000;do
  for tag in A B; do
   sudo -n unshare -n bash tools/t31/sample.sh "$n" "target/t31/$tag/delta" >"target/t31/raw/delta-$tag-$n-$i" 2>&1
  done
 done
done
echo PASS
