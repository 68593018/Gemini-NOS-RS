#!/bin/bash
set -euo pipefail
for n in 1000 10000 100000 1000000; do
 for kind in rib fib; do
  for trial in {0..5}; do
   sizes=(0 64 128 256 512 1024)
   if ((trial%2)); then sizes=(1024 512 256 128 64 0); fi
   for size in "${sizes[@]}"; do
    target/t33/memory33 "$kind" "$n" "$trial" "$size"
   done
  done
 done
done
