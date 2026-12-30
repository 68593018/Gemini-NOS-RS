#!/usr/bin/env bash
set -eo pipefail
source ~/.cargo/env
d=${1:?output}/perf
mkdir -p "$d"
src=tools/t30/r2
git diff --exit-code 30f7e7b 7eee16e -- crates products Cargo.lock Cargo.toml
{ git rev-parse HEAD; uname -a; rustc -Vv; sha256sum target/t29/B/nos-router target/r2/{nos-router,trace/nos-router,memory/tests} target/release/nos-cli; } >"$d/env"
sample(){
    local name=$1
    shift
    if grep -Fxq "$name" "$d/done" 2>/dev/null; then return; fi
    date -u
    echo "$name"
    if test -e "$d/$name";then mv "$d/$name" "$d/$name-$(date +%s).old";fi
    "$@" >"$d/$name" 2>&1
    echo "$name" >>"$d/done"
}
lab(){ bash "$src/net.sh" "$src/product.py" "$@"; }
sample memory target/r2/memory/tests r2_memory --nocapture
for i in {0..5};do
    for n in 1000 10000;do
        sample normal-$n-$i lab normal B "$n" "$i"
        if ((i%2));then order='B A';else order='A B';fi
        for tag in $order B-trace; do
            sample "$tag-$n-$i" lab batch "$tag" "$n" "$i"
        done
    done
done
sample cold lab cold B-trace 10000 0
