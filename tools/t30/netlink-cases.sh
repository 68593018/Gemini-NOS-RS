#!/usr/bin/env bash
set -euo pipefail
p=198.51.100.0/24
show(){ ip -N -4 -o route show table main exact "$p" | sed 's/[[:space:]]*$//'; }
expect(){
    local rows
    rows=$(show)
    printf 'main: %s\n' "${rows:-empty}"
    if [[ $1 == empty ]];then test -z "$rows";else
        grep -Fq "$1" <<<"$rows"
        test "$(wc -l <<<"$rows")" -eq "${2:-1}"
    fi
}
if [[ $1 == interleave ]];then
    test "$(readlink /proc/self/ns/net)" != "${R1_PARENT:?}"
    echo 'external writer after existing(), before RTM_NEWROUTE'
    ip route del "$p" via 192.0.2.2 dev r1a proto 242 metric 4242
    ip route add "$p" via 192.0.2.3 dev r1a proto static metric 4242
    expect 'via 192.0.2.3 dev r1a proto 4 metric 4242'
    exit
fi
export R1_PARENT=$1
test "$(readlink /proc/self/ns/net)" != "$R1_PARENT"
test "$(ip -o link show |wc -l)" = 1
echo "isolated netns parent=$1 test=$(readlink /proc/self/ns/net)"
bin=$2
for dev in r1a r1b;do
    ip link add "$dev" type dummy
    ip link set "$dev" up
done
ip addr add 192.0.2.1/24 dev r1a
ip addr add 203.0.113.1/24 dev r1b
op(){ "$bin" "$R1_PARENT" "$1" "${3:-192.0.2.2}" "${4:-r1a}" "${5:-4242}" "${6:-254}" "$2"; }
a='via 192.0.2.2 dev r1a proto 242 metric 4242'
b='via 203.0.113.2 dev r1b proto 242 metric 4242'
echo '01 add, duplicate, replace gateway and output'
op add ok; expect "$a"
op add exists; expect "$a"
op replace ok 192.0.2.3; expect 'via 192.0.2.3 dev r1a proto 242 metric 4242'
op replace ok 203.0.113.2 r1b; expect "$b"
echo '02 wrong gateway, output, metric, table'
op delete absent 203.0.113.3 r1b; expect "$b"
op delete absent 203.0.113.2 r1a; expect "$b"
op delete absent 203.0.113.2 r1b 4243; expect "$b"
op delete absent 203.0.113.2 r1b 4242 255; expect "$b"
echo '03 exact delete, missing delete and replace'
op delete ok 203.0.113.2 r1b; expect empty
op delete absent; op replace missing; expect empty
echo '04 invalid next hop and output'
op add reject 198.18.0.2; op add reject 192.0.2.2 missing; expect empty
op add ok; op replace reject 198.18.0.2; expect "$a"
op replace reject 192.0.2.2 missing; expect "$a"
echo '05 external different metric'
ip route add "$p" via 192.0.2.3 dev r1a proto static metric 5000
expect "$a" 2
op delete ok
expect 'via 192.0.2.3 dev r1a proto 4 metric 5000'
op add ok; expect "$a" 2
op replace ok 203.0.113.2 r1b; expect "$b" 2
op delete ok 203.0.113.2 r1b; expect 'via 192.0.2.3 dev r1a proto 4 metric 5000'
ip route del "$p" via 192.0.2.3 dev r1a proto static metric 5000
echo '06 external same metric, different protocol'
ip route add "$p" via 192.0.2.2 dev r1a proto static metric 4242
op add exists; op replace invalid 203.0.113.2 r1b; op delete absent
expect 'via 192.0.2.2 dev r1a proto 4 metric 4242'
ip route del "$p" via 192.0.2.2 dev r1a proto static metric 4242
echo '07 external protocol reuse, independent origin'
ip route add "$p" via 192.0.2.3 dev r1a proto 242 metric 4242
expect 'via 192.0.2.3 dev r1a proto 242 metric 4242'
op replace ok 203.0.113.2 r1b; expect "$b"
op delete ok 203.0.113.2 r1b
echo '08 external takeover in replace interval'
op add ok; expect "$a"
op race ok 203.0.113.2 r1b; expect "$b"
op delete ok 203.0.113.2 r1b; expect empty
echo '09 external path with preferred source'
ip route add "$p" via 192.0.2.2 dev r1a proto 242 metric 4242 src 192.0.2.1
expect 'src 192.0.2.1'
op checked-delete invalid; expect 'src 192.0.2.1'
op delete ok; expect empty
echo '10 external identical path after loss of ownership'
op add ok; expect "$a"
ip route del "$p" via 192.0.2.2 dev r1a proto 242 metric 4242
ip route add "$p" via 192.0.2.2 dev r1a proto 242 metric 4242
expect "$a"
op delete ok; expect empty
echo 'PASS reproduced unsafe replace and delete in disposable netns'
