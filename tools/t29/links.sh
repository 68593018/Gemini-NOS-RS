#!/usr/bin/env bash
set -euo pipefail
d=${OUT:-target/verification/t29}/links
mkdir -p "$d"
for i in 0 1 2 3 4 5;do
    order="A B"
    if ((i%2==0));then order="B A";fi
    for tag in $order;do
        for n in 1000 10000;do
            echo "$(date -u +%FT%TZ) $tag $n $i" >>"$d/order"
            uptime >> "$d/load"
            sudo -n env PYTHONPATH="$PWD/scripts:$PWD/tools/t28" python3 -Bu tools/t29/links.py "$tag" "$n" "$i" >"$d/$tag-$n-$i" 2>&1
        done
    done
done
