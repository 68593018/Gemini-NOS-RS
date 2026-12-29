#!/usr/bin/env bash
# Exercise the EXIT trap with a failing process and a real timeout.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp scripts/.t9-XXXXXX)
trap 'rm -f "$tmp"' EXIT
for status in 1 124; do
    cmd='ns exec "$a" false'
    if [[ $status == 124 ]]; then cmd='ns exec "$a" timeout 1 sleep 10'; fi
    sed "/^target_ns=/a $cmd" scripts/linux-test.sh >"$tmp"
    actual=0
    output=$(bash "$tmp") || actual=$?
    printf '%s\nexit=%d\n' "$output" "$actual"
    [[ $actual == "$status" ]]
    names=$(awk '/^removed / {print $2, $3}' <<<"$output")
    [[ "$names" == t9a-*" t9b-"* ]]
    for name in $names; do
        [[ ! -e /run/netns/$name ]]
    done
done
echo "PASS V27 failure and timeout"
