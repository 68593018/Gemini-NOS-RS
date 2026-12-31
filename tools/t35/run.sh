#!/bin/bash
set -euo pipefail
source ~/.cargo/env
d=target/t35/raw
bin=target/t35/build/release/examples
mkdir -p "$d"/{memory,linux}
record(){
    local file=$1
    shift
    { date -u +%FT%T.%NZ; echo "$file"; uptime; free -k; ps -eo comm,pcpu,etime --sort=-pcpu | head -12 || true; } >>"$d/order"
    "$@" >"$d/$file" 2>&1
    date -u +%FT%T.%NZ >>"$d/order"
}
case "$1" in
soak)
    pids=()
    for mode in current 2; do
        bash tools/t30/r2/net.sh tools/t35/soak.py "$mode" 1800 >"$d/soak-$mode" 2>&1 &
        pids+=("$!")
    done
    result=0
    for pid in "${pids[@]}"; do wait "$pid" || result=1; done
    exit "$result";;
memory)
    for i in 0 1 2 3 4 5; do
        for n in 1000 10000 100000 1000000; do
            record "memory/core-$n-$i" "$bin/core35" "$n"
            record "memory/index-$n-$i" "$bin/storage28" rib_index "$n"
            record "memory/p5-$n-$i" env CORE_HIST="$PWD/$d/memory/hist-$n-$i" "$bin/core-bench" P5-read "$n" 64 0
            if (( n>=10000 )); then record "memory/route-$n-$i" "$bin/route-scale" "$n"; fi
        done
    done;;
linux)
    for v in 'idle B 0' 'idle B 1' 'idle B 1000' 'idle B 10000' 'idle B 16384' 'ports B 100' 'ports B 1000' 'route B 100' 'route B 1000' 'route B 10000' 'route B 16384' 'route T 1000' 'route T 10000' 'route T 16384' 'runtime B 10000'; do
        read -r test tag n <<<"$v"
        record "linux/$test-$tag-$n" bash tools/t30/r2/net.sh tools/t35/product.py "$test" "$tag" "$n" 6
    done
    record peaks bash tools/t30/r2/net.sh tools/t35/peaks.py
    record parse bash tools/t30/r2/net.sh target/t35/perf32.py trace
    record aba bash tools/t30/r2/net.sh tools/t35/aba.py
    record diagnostic bash tools/t30/r2/net.sh tools/t35/aba.py trace
    record pause bash tools/t30/r2/net.sh -c 'import sys;sys.path.insert(0,"tools/t35");import product;product.stream.run(10000,"pause")';;
*) exit 2;;
esac
