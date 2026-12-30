"""Summarize the raw probe CSVs, excluding warm-up round zero."""
from collections import defaultdict
from pathlib import Path
from statistics import median
import csv
import sys

root = Path(sys.argv[1])
times = defaultdict(list)
for backend,n,r,op,k,ns in csv.reader((root/"perf.csv").open()):
    if int(r):
        times[backend,int(n),op,int(k)].append(float(ns))

def span(values):
    assert len(values)==3
    return f"{median(values):.1f} [{min(values):.1f}, {max(values):.1f}]"

def table(keys):
    print("|后端|N|"+"|".join(f"{op} K{k}" for op,k in keys)+"|")
    print("|---|---|"+"---|"*len(keys))
    for backend in ["hash","tree"]:
        for n in [1000,10000,100000,1000000]:
            print(f"|{backend}|{n}|"+"|".join(span(times[backend,n,op,k]) for op,k in keys)+"|")
    print()

print("""# RS-T23 性能报告

在同一 ARM64 双核 Linux 主机运行 Release，见 [环境](evidence/RS-T23/host.log)。
使用 1..=N 的 u64 键值，访问序列 (7919i + 17) mod N + 1，标准库 HashMap 保留随机哈希盐。
旧 Config<Whole> 始终使用 HashMap，tree 行的旧列也以它作参照。每组预热一轮，三轮正式测量，
按轮交替先测旧或新。表中时间为每轮平均 ns 的中位数 [最小, 最大]，含计时开销，微小差异不作排名。
[原始记录](evidence/RS-T23/perf.csv) 列为 backend,N,round,op,K,ns。
[改动前单独基线](evidence/RS-T23/legacy.csv) 为 N,round,begin_ns。

## 创建和单次操作

total 包括 Begin 和首次修改，不包含释放。单项 add/modify/delete 从 Begin 之后计时。
旧模型的 edit 本身只返回可变引用，整体复制发生在 Begin。\n""")
table([("old_begin",0),("begin",0),("old_modify_total",1),("modify_total",1)])
table([(x,1) for x in ["add","modify","delete","repeat","hit","fallback"]])
for op in ["batch_edit","cancel","coexist"]:
    print(f"## {op}\n")
    table([(op,k) for k in ([1,4,16,32] if op=="coexist" else [1,10,100,1000])])
print("""batch_edit 是 K 次不同键修改的合计，cancel 单独计时。coexist 为 K 个同时存活的 Candidate 各编辑一键并整体释放，包含 Vec。

## 内存

[独立进程记录](evidence/RS-T23/memory.csv) 为 round,tree,N,K,count,stage,对象字节,RSS KiB,PSS KiB。
以下为百万表项的 PSS 差值，基于 /proc/self/smaps_rollup，包含分配器预留、页粒度与采样误差。
running 减 base 估算固定成本，live 减 running 除以副本数估算每份增量，
released 减 running 反映释放后进程仍驻留的空间。小样本的页差可能为零。
每次修改移入一个 8 B Key，克隆一次 8 B Original，移入一个 8 B Desired。
两个 Option<u64> 共 32 B，连键为 40 B 有效槽。其余含 Candidate 本体、
类型索引、Box、哈希控制字节、空槽及分配器开销，无法从 PSS 独立精确归因。

|后端|K|份数|Running KiB|每份 B|合计 KiB|释放后差值 KiB|
|---|---|---|---|---|---|---|""")
mem=defaultdict(dict)
for r,tree,n,k,count,stage,size,rss,pss in csv.reader((root/"memory.csv").open()):
    if int(r) and int(n)==1000000:
        mem[tree,int(k),int(count),int(r)][stage]=int(pss)
for tree,k,count in sorted({key[:3] for key in mem}):
    samples=[mem[tree,k,count,r] for r in range(1,4)]
    def diff(end,start,scale=1):
        return span([(s[end]-s[start])*scale for s in samples])
    print("|"+"|".join(["tree" if tree=="true" else "hash",str(k),str(count),diff("running","base"),diff("live","running",1024/count),diff("live","running"),diff("released","running")])+"|")
print(f"\n空 Candidate 本体 {size} B，空 HashMap 不分配桶。释放后仍驻留的页面可由分配器复用。")
