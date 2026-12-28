#!/usr/bin/env bash
# Run from b58468c with full history. Preserve native raw files and histograms.
set -euo pipefail
out="$PWD/target/paired"
mkdir -p "$out"
{ uname -a; lscpu; free -b; rustc -Vv; cargo -V; } >"$out/host.log"
for rev in 021389c949481fa6b82e436857fd0aa48d1f72d2 b58468cc6a77cf0edee7f88de131c6a1c3e1807c; do
    dest="$out/${rev:0:7}"
    mkdir -p "$dest"
    ./scripts/subscription-bench.sh "$rev" --scenarios P2,P3,P4,P6,P9 --sizes 100000,1000000 --batches 1,64,256 | tee "$dest/sub.log"
    mv "$(head -1 "$dest/sub.log")" "$dest/sub"
    mv target/subscription/build "target/subscription/build-${rev:0:7}"
    git worktree add --detach "$dest/src" "$rev"
    (
        cd "$dest/src"
        ./scripts/core-bench.sh --mode standard --scenario P5-random,P5-hot,P2-B,P2-C --subscribers 4 --batch 64 | tee "$dest/core.log"
        mv "$(head -1 "$dest/core.log")" "$dest/core"
    )
    git worktree remove --force "$dest/src"
    python3 scripts/core-check.py "$dest/core"
    for folder in sub core; do (cd "$dest/$folder" && sha256sum *.csv > SHA256SUMS); done
done
python3 scripts/subscription-compare.py "$out/021389c/sub" "$out/b58468c/sub" >"$out/pair.csv"
python3 - "$out/pair.csv" <<'PY'
import csv, sys
hot = [r for r in csv.DictReader(open(sys.argv[1])) if r["case"]=="P6" and r["batch"]=="256"]
assert len(hot)==2 and all(int(r["after_hash"]) < int(r["before_hash"])//2 for r in hot)
PY
