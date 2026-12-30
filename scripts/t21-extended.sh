#!/usr/bin/env bash
set -euo pipefail
out=${1:-target/verification/t21}
mkdir -p "$out"
python3 scripts/t21-build.py --extended
sha256sum target/t21-extended >"$out/extended.sha256"
for trial in 0 1 2 3; do
    target/t21-extended load 1 lpm shared | sed "s/^/$trial,/"
done >"$out/extended.csv"
