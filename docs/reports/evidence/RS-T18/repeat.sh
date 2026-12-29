#!/bin/bash
# Run from the repository root with the two Release directories and output directory.
set -euo pipefail
python3 -Bu scripts/t18-compare.py "$2" "$1" memory 21 > "$3/memory-repeat.log"
sudo -n python3 -Bu - "$1" "$2" > "$3/interface-repeat.log" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "scripts")
import nos_lab
from perf_lab import interfaces
for i in range(20):
    for d in (sys.argv[2], sys.argv[1]) if i%2 == 0 else (sys.argv[1], sys.argv[2]):
        print("release", d)
        nos_lab.ROUTER = Path(d)/"nos-router"
        nos_lab.CLIENT = Path(d)/"nos-cli"
        interfaces([100], 0, False)
PY
