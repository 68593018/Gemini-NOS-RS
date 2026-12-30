#!/usr/bin/env bash
set -euo pipefail
out=$(realpath "$1")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for rev in t26 t27;do
    sha=HEAD
    if [[ "$rev" == t26 ]];then sha=4bd5b0797968bd09ee82f116057e8ffe3bcb17b5;fi
    mkdir "$tmp/$rev"
    git archive "$sha" Cargo.toml Cargo.lock crates products tools | tar -xC "$tmp/$rev"
    cp tools/t27/paired.rs "$tmp/$rev/products/router/paired.rs"
    (
        cd "$tmp/$rev"
        printf '\n[[example]]\nname="paired27"\npath="paired.rs"\n' >> products/router/Cargo.toml
        cargo build --release --locked -p nos-router --example paired27
    )
done
for i in 0 1 2 3;do
    order="t26 t27"
    if ((i%2)); then order="t27 t26";fi
    for rev in $order;do
        "$tmp/$rev/target/release/examples/paired27" | sed "s/^/$i,$rev,/"
    done
done > "$out/paired.csv"
test "$(wc -l <"$out/paired.csv")" = 32
