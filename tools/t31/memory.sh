set -eu
d=target/t31/raw
git diff --exit-code 53344841 HEAD -- crates/router/route crates/router/forwarding crates/platform/src/data
sha256sum target/t29/B-scale target/r2/memory/tests >"$d/memory.sha"
for i in {0..5}; do target/t29/B-scale 10000 >"$d/scale-$i" 2>&1;done
target/r2/memory/tests r2_memory --nocapture >"$d/memory" 2>&1
