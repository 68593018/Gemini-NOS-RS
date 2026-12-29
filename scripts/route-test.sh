#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source "${HOME}/.cargo/env" 2>/dev/null || command -v cargo
mode=${1:-all}
if [[ $mode == all ]]; then "$0" functional; exec "$0" stress; fi
[[ "$mode" == stress || "$mode" == functional ]]
cargo build --locked -p nos-network --features interface,route --example route-check --release
bin=$PWD/target/release/examples/route-check
id=$(cat /proc/sys/kernel/random/uuid)
a=t11a-$id
b=t11b-$id
tmp=$(mktemp -d)
ns() { sudo -n ip netns "$@"; }
cleanup() {
    set +e
    rm -rf "$tmp"
    for name in "$a" "$b"; do
        if [[ -e /run/netns/$name ]]; then ns del "$name" || exit 1; fi
    done
    [[ ! -e /run/netns/$a && ! -e /run/netns/$b ]] || exit 1
    echo "removed $a $b"
}
trap cleanup EXIT
trap 'exit 1' INT TERM
uname -a
date -u
echo "$a $b"
ns add "$a"
ns add "$b"
sudo -n ip -n "$a" link add veth_nos type veth peer name veth_peer netns "$b"
sudo -n ip -n "$b" link set veth_peer up
sudo -n ip -n "$b" addr add 192.0.2.2/24 dev veth_peer
ns exec "$a" sh -c 'id; grep CapEff /proc/self/status; readlink /proc/self/ns/net'
target_ns=$(ns exec "$a" readlink /proc/self/ns/net)
[[ "$target_ns" != "$(readlink /proc/self/ns/net)" ]]
if [[ $mode != stress ]]; then
    ns exec "$a" env T11_STARTUP="$tmp/startup" T11_NETNS="$target_ns" timeout 60 "$bin" functional
fi
if [[ $mode != functional ]]; then
    ns exec "$a" env T11_STARTUP="$tmp/startup" T11_NETNS="$target_ns" timeout 390 "$bin" stress
fi
ns exec "$a" ip -o link show veth_nos | grep 'mtu 1500 '
ns exec "$a" ip -4 -o addr show dev veth_nos | grep '192.0.2.1/24'
routes=$(ns exec "$a" ip -4 route show table all)
echo "$routes"
if grep -v "proto kernel" <<<"$routes" | grep .; then exit 1; fi
echo "PASS V37 only kernel generated routes"
ns exec "$a" ping -I veth_nos -c 2 -W 2 192.0.2.2
echo "PASS V36 $(uname -m)"
