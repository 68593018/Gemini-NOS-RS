#!/usr/bin/env bash
set -euo pipefail
# Reuse T28 probes for the unchanged Patricia and lock implementations.
d=${OUT:-target/verification/t29}/risk
mkdir -p "$d"
sha256sum target/t28/{A-storage,B-storage,locks} >"$d/binaries"
for i in 0 1 2 3 4 5;do
    order='A B'
    if ((i%2));then order='B A';fi
    for tag in $order;do
        for table in rib fib;do
            target/t28/$tag-storage "$table" 1000000 >"$d/$tag-$table-$i.csv"
        done
    done
    for table in rib fib;do
        target/t28/B-storage "${table}_index" 1000000 >"$d/index-$table-$i.csv"
    done
    target/t28/B-storage concurrent >"$d/concurrent-$i.csv"
    target/t28/locks concurrent >"$d/locks-$i.csv"
done
