#!/usr/bin/env bash
# Run on an idle Linux test machine with sudo and bpftrace.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:-target/verification/t19}
mkdir -p "$out"
base=$(mktemp -d)
trap 'rm -rf "$base"' EXIT
unset CARGO_TARGET_DIR
git archive 5b8bb7f74e5229e4d8202c670c6c89ee869c13f3 | tar -xC "$base"
mkdir -p "$base"/{tools/t19,crates/platform/examples}
cp tools/t19/measure.rs "$base/tools/t19/"
cp crates/platform/examples/t19-generic.rs "$base/crates/platform/examples/"
(cd "$base" && cargo build --locked --release -p nos-platform --example t19-generic)
cargo build --locked --release -p nos-platform --example t19-generic --example t19-public
new=target/release/examples
old="$base/$new"
sha256sum "$old/t19-generic" "$new"/t19-{generic,public} >"$out/bench.sha256"
bash scripts/t19-alloc.sh "$old/t19-generic" "$new"/t19-{generic,public} >"$out/alloc.log"
python3 scripts/t19-directory.py >"$out/directory.jsonl"
python3 scripts/t19-phases.py >"$out/phases.csv"
python3 scripts/t19_perf.py run "$old" "$new" "$out/perf.jsonl"
python3 scripts/t19_perf.py summary "$out/perf.jsonl" >"$out/summary.jsonl"
