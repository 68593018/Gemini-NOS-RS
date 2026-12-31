# Fail the first ACK receive after a successful setlink, not the write.
set -eu
d=target/t31/raw
run(){
 sudo -n unshare -n bash tools/t31/sample.sh 10 strace -e sendto,recvfrom,write "$@" target/t31/B/interface-check
}
run >"$d/control.csv" 2>"$d/control.log"
number=$(awk '/^recvfrom/{n++} /^sendto.*RTM_SETLINK/{print n+1;exit}' "$d/control.log")
run -e inject=recvfrom:error=ETIMEDOUT:when="$number" >"$d/unknown.csv" 2>"$d/unknown.log"
grep -A1 -m1 '^sendto.*RTM_SETLINK' "$d/unknown.log" | grep 'recvfrom(6,.*ETIMEDOUT.*INJECTED'
grep -q '^10,up,[0-9]*,1,' "$d/unknown.csv"
test "$(grep -c '^sendto.*RTM_GETLINK' "$d/unknown.log")" = 2
echo PASS
