#!/usr/bin/env bash
set -euo pipefail
source "$HOME/.cargo/env"
out=$(realpath -m "${1:?new directory}")
mkdir "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
src=$(realpath "$(dirname "$0")")
git archive 7eee16ea89664bde3ec6beea6252bd94f951bf63 Cargo.toml Cargo.lock crates products tools | tar xC "$tmp"
python3 tools/t29/probe.py "$tmp" B
python3 "$src/trace.py" "$tmp"
(cd "$tmp"; cargo build --locked --release -p nos-router --bin nos-router)
bin="$tmp/target/release/nos-router"
sha256sum "$bin" > "$out/binary"
run_lab() {
    sudo -n env PYTHONPATH="$PWD/scripts:$PWD/tools/t28:$PWD/tools/t29" python3 -Bu -c '
import network as t, sys
from pathlib import Path
def select(_):
    t.m.nos_lab.ROUTER = Path(sys.argv[1])
t.select = t.m.select = select
n, cycles = map(int,sys.argv[2:])
if cycles < 0:
    t.m.run("A-trace",n,0)
else:
    t.exercise("A-trace",n,0,cycles)' "$bin" "$@"
}
for n in 1000 10000; do
    run_lab "$n" -1 >"$out/$n.log" 2>&1
    run_lab "$n" 0 >"$out/$n-batch.log" 2>&1
done
run_lab 10000 20 >"$out/cold.log" 2>&1
