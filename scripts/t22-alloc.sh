#!/usr/bin/env bash
set -euo pipefail
python3 - <<'PY'
from pathlib import Path
import subprocess as sp, json
build=sp.check_output(["cargo","build","-p","nos-platform","--locked","--release","--message-format=json"],text=True)
libs=[f for x in map(json.loads,build.splitlines()) for f in x.get("filenames",[]) if f.endswith((".rlib",".so"))]
args=[]
for name in ["nos_contract","nos_platform"]:
    lib,=[f for f in libs if Path(f).name.startswith("lib"+name+"-") or Path(f).name=="lib"+name+".rlib"]
    args.extend(["--extern",name+"="+lib])
sp.run(["rustc","-O","--edition=2024","tools/t22/alloc.rs",*args,"-o","target/t22-alloc",*sorted({"-Ldependency="+str(Path(f).parent) for f in libs})],check=True)
PY
bin=$(realpath target/t22-alloc)
libc=$(ldd "$bin" | awk '$1=="libc.so.6"{print $3}')
for n in 1000 10000 100000 1000000; do
 for op in public copy generic trie reader ancestors; do
  echo "$op $n"
  sudo -n bpftrace -q -c "$bin $op $n" -e "
uprobe:$bin:*allocation_window* /pid==cpid/ { @phase=1; @windows++; }
uretprobe:$bin:*allocation_window* /pid==cpid/ { @phase=0; }
uprobe:$bin:*positive_control* /pid==cpid/ { @phase=2; }
uretprobe:$bin:*positive_control* /pid==cpid/ { @phase=0; }
uprobe:$libc:malloc,uprobe:$libc:calloc,uprobe:$libc:realloc,uprobe:$libc:posix_memalign /pid==cpid/ {
 if (@phase==1) { @hits++; } else if (@phase==2) { @control++; }
}
END {printf(\"windows=%lld allocations=%lld positive=%lld\\n\",@windows,@hits,@control);clear(@phase);clear(@windows);clear(@hits);clear(@control);}" | grep -Ex 'windows=1 allocations=[0-9]+ positive=100'
 done
done
