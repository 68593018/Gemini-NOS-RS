#!/bin/bash
set -euo pipefail
source ~/.cargo/env
d=target/t33/raw/extra
mkdir -p "$d"
sed -e 's@target/t32@target/t33@g' -e 's@target/release/nos-router@target/t33/B/nos-router@g' tools/t32/regress.sh >target/t33/regress.sh
OUT="$d" bash target/t33/regress.sh
sed 's@target/r2/nos-router@target/t33/B/nos-router@' tools/t30/r2/diff.py >target/t33/forward.py
bash tools/t30/r2/net.sh target/t33/forward.py >"$d/diff-fwd" 2>&1
bash tools/t30/r2/ack.sh >"$d/ack" 2>&1
sed 's@target/t32@target/t33@g' tools/t32/compat.py >target/t33/compat.py
bash tools/t30/r2/net.sh target/t33/compat.py >"$d/compat" 2>&1
echo PASS
