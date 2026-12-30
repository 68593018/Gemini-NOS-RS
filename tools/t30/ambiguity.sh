#!/usr/bin/env bash
set -euo pipefail
sudo -n unshare --net bash -eu <<'NET' | sed 's/[[:space:]]*$//'
ip link add test0 type dummy
ip link set test0 up
ip addr add 192.0.2.1/24 dev test0
p=198.51.100.0/24
ip route add "$p" via 192.0.2.2 dev test0 proto 242 metric 4242
before=$(ip -4 route get fibmatch 198.51.100.1)
echo "before fibmatch: $before"
ip -4 route show table main exact "$p"
ip route add "$p" via 192.0.2.3 dev test0 proto static metric 5000
after=$(ip -4 route get fibmatch 198.51.100.1)
echo "after fibmatch: $after"
ip -4 route show table main exact "$p"
test "$before" = "$after"
test "$(ip -4 route show table main exact "$p" | wc -l)" = 2
NET
