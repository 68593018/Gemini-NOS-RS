#!/bin/bash
set -euo pipefail
d=target/t33/raw
sha256sum target/t33/{A,B,AT,BT}/nos-router target/t33/{A,B}/nos-cli target/t33/memory33 >"$d/binaries"
for mode in perf trace; do
 bash tools/t30/r2/net.sh tools/t33/perf.py "$mode" >"$d/$mode" 2>&1
done
bash tools/t33/memory.sh >"$d/memory.csv"
python3 -B tools/t33/stats.py "$d" docs/reports/evidence/RS-T33
