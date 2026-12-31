#!/usr/bin/env bash
set -euo pipefail
d=${OUT:-target/t32/raw}
run_lab() { bash tools/t30/r2/net.sh "$@"; }
run_lab tools/t32/functional.py >"$d/functional" 2>&1
for case in association diff; do
 sed 's@target/t31/B/nos-router@target/release/nos-router@' "tools/t31/$case.py" >"target/t32/$case.py"
 run_lab "target/t32/$case.py" >"$d/$case" 2>&1
done
run_lab target/t32/diff.py "$d/diff" >"$d/replay-if" 2>&1
run_lab -c 'import lab as m
m.select=lambda _:None
m.run("B",10000,1)' >"$d/scale" 2>&1
cargo test --locked -p nos-route --lib incremental_replay -- --nocapture >"$d/replay" 2>&1
cargo test --locked -p nos-forwarding --lib >"$d/forwarding" 2>&1
cargo test --locked --release -p nos-router --test prefix28 >"$d/prefix" 2>&1
echo PASS
