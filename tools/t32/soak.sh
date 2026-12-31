#!/bin/bash
set -eu
d=${OUT:-target/t32/raw}
mkdir -p "$d"
pids=()
for mode in current 2; do
 bash tools/t30/r2/net.sh -c 'import network as t,sys
t.m.select=lambda _:None
t.m.nos_lab.ROUTER=t.Path("target/t32/B/nos-router").resolve()
t.stress(sys.argv[1],600)' "$mode" >"$d/soak-$mode" 2>&1 &
 pids+=("$!")
done
for pid in "${pids[@]}"; do wait "$pid"; done
python3 -B tools/t29/stability.py "$d" > "$d/stability.md"
