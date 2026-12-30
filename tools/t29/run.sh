#!/usr/bin/env bash
set -euo pipefail
source "$HOME/.cargo/env"
d=$(realpath -m "${OUT:-target/verification/t29}")
src=$(realpath "$(dirname "$0")")
mkdir -p "$d"
net(){
    sudo -n env PYTHONPATH="$PWD/scripts:$PWD/tools/t28" python3 -Bu "$src/network.py" "$@"
}
sample(){
    local file=$1
    shift
    if [[ ${RESUME:-0} == 1 ]] && grep -Fxq "$file" "$dir/completed";then return;fi
    if [[ -f "$dir/$file" ]];then
        mkdir -p "$dir/previous"
        mv "$dir/$file" "$dir/previous/$(date +%s)-$file"
    fi
    { date -u; uptime; free -k; nproc; ps -eo comm,pcpu --sort=-pcpu|head -10 || true; } >>"$dir/host"
    echo "$(date -u +%FT%TZ) $file" | tee -a "$dir/order"
    "$@" >"$dir/$file" 2>&1
    echo "$file" >>"$dir/completed"
}
series(){
    for n in 1000 10000 100000 1000000;do
        sample "$tag-mem-$n-$i" "target/t29/$tag-scale" "$n"
    done
    for n in 1000 10000;do
        for v in "$tag" "$tag-trace";do
            sample "$v-net-$n-$i" net normal "$v" "$n" "$i"
        done
        sample "$tag-batch-$n-$i" net extra "$tag" "$n" "$i" 0
    done
}
case "$1" in
build) bash "$src/build.sh" "$2" "$3" >"$d/$2.build" 2>&1;;
baseline)
    tag=A; i=0; dir=$d/before; mkdir -p "$dir"
    net diff A >"$d/A.diff" 2>&1
    series
    sample cold net extra A-trace 10000 0 1;;
perf)
    dir=$d/perf; mkdir -p "$dir"
    for i in 0 1 2 3 4 5;do
        order="A B"
        if ((i%2==0));then order="B A";fi
        for tag in $order; do series; done
    done
    for i in 1 2 3 4;do
        order="A B"
        if ((i%2==0));then order="B A";fi
        for tag in $order; do sample "$tag-cold-$i" net extra "$tag-trace" 10000 "$i" 5; done
    done;;
diff)
    net diff B >"$d/B.diff" 2>&1
    python3 tools/t28/diff.py "$d" >"$d/diff.log";;
soak)
    pids=()
    for mode in current 2;do
        net soak "$mode" 600 >"$d/soak-$mode" 2>&1 &
        pids+=("$!")
    done
    for pid in "${pids[@]}";do wait "$pid";done;;
risk) bash "$src/risk.sh";;
regression) bash "$src/regression.sh";;
report)
    python3 -B "$src/report.py" "$d" > "$d/performance.md"
    python3 -B "$src/stability.py" "$d" > "$d/stability.md";;
verify) python3 -B "$src/verify.py" "$d";;
*) exit 2;;
esac
