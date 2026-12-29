#!/usr/bin/env bash
# Probe allocator calls only inside the instrumented loop, excluding setup and writer activity.
set -euo pipefail
for input in "$@"; do
 bin=$(realpath "$input")
 libc=$(ldd "$bin" | awk '$1=="libc.so.6"{print $3}')
 echo "$bin"
 sudo -n bpftrace -q -c "$bin alloc 1" -e "
uprobe:$bin:*allocation_window* /pid==cpid/ { @phase=1; @windows++; }
uretprobe:$bin:*allocation_window* /pid==cpid/ { @phase=0; }
uprobe:$bin:*positive_control* /pid==cpid/ { @phase=2; }
uretprobe:$bin:*positive_control* /pid==cpid/ { @phase=0; }
uprobe:$libc:malloc,uprobe:$libc:calloc,uprobe:$libc:realloc,uprobe:$libc:posix_memalign /pid==cpid/ {
 if (@phase==1) { @hits++; } else if (@phase==2) { @control++; }
}
END {printf(\"windows=%lld allocations=%lld positive=%lld\\n\",@windows,@hits,@control);clear(@phase);clear(@windows);clear(@hits);clear(@control);}" |tee /dev/stderr |grep -qx "windows=2 allocations=0 positive=100"
done
