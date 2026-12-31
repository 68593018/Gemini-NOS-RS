#!/bin/bash
set -euo pipefail
source ~/.cargo/env
d=target/t35/raw
cargo test --locked -p nos-router --test assembly34 >"$d/assembly" 2>&1
python3 tools/t34/edges.py >"$d/edges" 2>&1
bash tools/t34/features.sh >"$d/features" 2>&1
for step in build check regression; do bash scripts/t27.sh "$step" "$d" >"$d/$step.log" 2>&1; done
for name in regress.sh client.py; do
    sed 's@target/t33@target/t35@g' tools/t33/$name >target/t35/run-$name
done
python3 -B target/t35/run-client.py >"$d/client" 2>&1
bash target/t35/run-regress.sh >"$d/extra.log" 2>&1
bash tools/t30/r2/net.sh target/t35/forward.py "$d/extra/diff-fwd" >"$d/extra/replay-fwd" 2>&1
echo PASS
