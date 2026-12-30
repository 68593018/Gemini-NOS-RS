#!/usr/bin/env bash
set -eo pipefail
source ~/.cargo/env
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
git archive 0932b950804af4f487834e09104ebf1ce86b76f8 Cargo.toml Cargo.lock crates products tools | tar -xC "$tmp"
sed 's/linux.replace_route/linux.replace_gateway_path/' tools/t30/netlink-r1.rs >"$tmp/tools/linux-check.rs"
cargo build --quiet --locked --manifest-path "$tmp/Cargo.toml" -p nos-platform --features linux-access --example linux-check
sed '/^echo .01/,$d' tools/t30/netlink-cases.sh >"$tmp/cases.sh"
cat >>"$tmp/cases.sh" <<'CASES'
op replace reject
expect empty
ip route add "$p" via 192.0.2.3 dev r1a proto static metric 18
external=$(show)
op add ok; expect "$a" 2
op replace ok 203.0.113.2 r1b; expect "$b" 2
op replace reject 198.18.0.2; expect "$b" 2
op delete ok 203.0.113.2 r1b
test "$(show)" = "$external"
ip route add "$p" via 192.0.2.3 dev r1a proto static metric 4242
before=$(show)
op add exists
test "$(show)" = "$before"
echo PASS
CASES
sudo -n unshare --net -- bash "$tmp/cases.sh" "$(readlink /proc/self/ns/net)" "$tmp/target/debug/examples/linux-check"
