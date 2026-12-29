#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source "${HOME}/.cargo/env" 2>/dev/null || command -v cargo
mode=${1:-all}
cargo build --locked -p nos-platform --features linux-access --example linux-check
bin=$PWD/target/debug/examples/linux-check
id=$(cat /proc/sys/kernel/random/uuid)
a=t9a-$id
b=t9b-$id
ns() { sudo -n ip netns "$@"; }
cleanup() {
    set +e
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
sudo -n ip -n "$a" link add veth_a type veth peer name veth_b netns "$b"
sudo -n ip -n "$b" link set veth_b up
ns exec "$a" sh -c 'id; grep CapEff /proc/self/status; readlink /proc/self/ns/net'
target_ns=$(ns exec "$a" readlink /proc/self/ns/net)
[[ "$target_ns" != "$(readlink /proc/self/ns/net)" ]]
if [[ $mode != stress ]]; then
    ns exec "$a" env T9_NETNS="$target_ns" timeout 60 "$bin" functional
    ns exec "$a" env T9_NETNS="$target_ns" timeout 15 setpriv --bounding-set=-net_admin --reuid=65534 --regid=65534 --clear-groups "$bin" permission
fi
if [[ $mode != functional ]]; then
    ns exec "$a" env T9_NETNS="$target_ns" timeout 390 "$bin" stress
fi
ns exec "$a" ip -o link show veth_a | grep 'mtu 1500 '
addresses=$(ns exec "$a" ip -4 -o addr show dev veth_a)
routes=$(ns exec "$a" ip -4 route show table all)
printf 'final addresses=%s routes=%s\n' "$addresses" "$routes"
[[ -z "$addresses" && -z "$routes" ]]
echo "PASS V27 $(uname -m)"
