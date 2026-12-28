#!/usr/bin/env bash
# Run at repository root. All regenerated data stay in an isolated Git archive.
set -euo pipefail
out=$(mktemp -d target/t7-review-XXXXXX)
git archive 42ded81 scripts docs/reports/evidence | tar -C "$out" -xf -
cd "$out"
root=docs/reports/evidence
python3 scripts/core-check.py "$root/RS-T6.1" --soak "$root/RS-T6.1/P8"
b="$root/RS-T6.2"
compare() {
    name=$1
    shift
    python3 scripts/subscription-compare.py "$@" > "$name.csv"
    cmp "$name.csv" "$b/$name.csv"
    echo "$name identical"
}
compare base-A "$b/base" "$b/A"
compare A-B "$b/A" "$b/B"
compare base-B "$b/base" "$b/B"
compare C-light "$b/C" "$b/C" work ''
compare C-copy "$b/C" "$b/C" work copy
c="$root/RS-T6.3"
python3 scripts/core-check.py "$c/local"
for arch in arm64 x86_64; do cp "$c/$arch/pair.csv" "$arch.csv"; done
python3 "$c/review.py" >review.log
cmp review.log "$c/review.log"
for arch in arm64 x86_64; do cmp "$arch.csv" "$c/$arch/pair.csv"; done
cat review.log
echo 'RS-T6.3 comparisons and review identical'
