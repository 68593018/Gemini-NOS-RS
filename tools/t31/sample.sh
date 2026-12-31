#!/bin/bash
set -eu
n=$1
shift
for ((i=0;i<n;i++)); do echo "link add d$i type dummy";done | ip -batch -
export T10_NETNS=$(readlink /proc/self/ns/net) T31_COUNT=$n
exec timeout 30 "$@"
