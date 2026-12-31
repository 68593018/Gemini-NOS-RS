#!/bin/bash
set -euo pipefail
for domains in server interface route forwarding interface,route interface,forwarding route,forwarding interface,route,forwarding; do
    echo "Management $domains"
    cargo test --locked -p nos-management --features "$domains" --lib --test selection34 selected_
    cargo tree --locked -p nos-management --features "$domains" -e normal --depth 1
done
for entry in 'nos-router forwarding' 'nos-route interface' 'nos-management unknown'; do
    read -r package feature <<< "$entry"
    if output=$(cargo check --locked -p "$package" --features "$feature" 2>&1); then
        exit 1
    fi
    echo "$output"
    grep -F "does not contain this feature" <<< "$output" >/dev/null
done
