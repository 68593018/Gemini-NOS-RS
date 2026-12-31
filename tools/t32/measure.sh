#!/usr/bin/env bash
set -euo pipefail
d=${OUT:-target/t32/raw}
mkdir -p "$d"
sha256sum target/t32/{A,B,AT,BT}/nos-router >"$d/binaries"
for name in trace perf links; do
  bash tools/t30/r2/net.sh tools/t32/perf.py "$name" >"$d/$name" 2>&1
done
python3 tools/t32/stats.py "$d" >"$d/performance.csv"
