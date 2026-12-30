"""Mirrored reruns of variable Reader/Resync and page timings. Run after soak."""
from pathlib import Path
from statistics import median
from collections import defaultdict
import csv
import subprocess as sp
import sys

out=Path(sys.argv[1])
if len(sys.argv)==2:
    with (out/"recheck.csv").open("w") as f:
        writer=csv.writer(f,lineterminator="\n")
        for trial in range(7):
            for n in (1000,10000,100000,1000000):
                for direction in (("reverse","forward") if trial%2 else ("forward","reverse")):
                    rows=sp.check_output(["taskset","-c","1","target/t22-base","hash16",str(n),direction],text=True)
                    for line in rows.splitlines():
                        writer.writerow([trial,n,"hash16",direction,*line.split(",")])
            for mode in ("ord","prefix"):
                for v in (["base","last","last","base"] if trial%2 else ["last","base","base","last"]):
                    rows=sp.check_output(["taskset","-c","1","target/t22-"+v,mode,"1000000"],text=True)
                    for line in rows.splitlines():
                        writer.writerow([trial,1000000,mode,v,*line.split(",")])
            f.flush()

d=defaultdict(list)
for trial,n,mode,v,op,*fields in csv.reader((out/"recheck.csv").open()):
    if int(trial):
        d[n,mode,v,op].append(float(fields[-1]))
def fmt(values):
    assert len(values)==12
    return f"{median(values):.2f} [{min(values):.2f}, {max(values):.2f}]"

print("""## 补充换序复测

稳定性测试结束后，单进程绑定 CPU 1，仍非独占。1 轮预热，6 轮正式，每轮各运行两次。读路径先后次序镜像，页对照为 ABBA / BAAB。每格为 12 个样本的中位数 [最小, 最大]。原始数据见 recheck.csv。读路径为 ns/项，扫描为 ns/行。

|项|泛型|公共|公共复制|泛型同步|公共同步|公共复制同步|
|---|---|---|---|---|---|---|""")
for n in ("1000","10000","100000","1000000"):
    row=[n]
    for op in ("handle","public","clone","resync-generic","resync-public","resync-public-copy"):
        s=d[n,"hash16","forward",op]+d[n,"hash16","reverse",op]
        row.append(fmt([v/int(n) if op.startswith("resync") else v for v in s]))
    print("|"+"|".join(row)+"|")
print("""
|索引|中页|原方案 ns/页|末项方案 ns/页|变化 %|
|---|---|---|---|---|""")
for m in ("ord","prefix"):
    for size in (64,128,256,1024):
        a,b=[d["1000000",m,v,f"page-mid-{size}"] for v in ("base","last")]
        print(f"|{m}|{size}|{fmt(a)}|{fmt(b)}|{100*(median(b)/median(a)-1):.2f}|")
