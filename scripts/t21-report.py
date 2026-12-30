"""Emit tables from measured medians and Linux process samples."""
from pathlib import Path
import csv
import re
import sys

out = Path(sys.argv[1])
data = {tuple(row[:5]): list(map(float,row[5:])) for row in csv.reader((out/"median.csv").open())} if sys.argv[2]=="perf" else {}


def table(head,rows):
    print()
    print("|"+"|".join(head)+"|")
    print("|"+"---|"*len(head))
    for row in rows:
        print("|"+"|".join(f"{v:.2f}" if isinstance(v,float) else str(v) for v in row)+"|")
    print()


def sample(w,mode,op,n=1000000,dist="random"):
    return data[str(w),str(n),mode,dist,op]


def perf():
    rows=[]
    for w in (32,128):
        for mode,batch in [("hash","batch-hash"),("tree","ord-tree"),("trie","ord-trie")]:
            def value(op):
                return sample(w,mode,op)[1]
            rows.append([w,mode,sample(w,mode,"build")[2]/1e6,value("get"),value("insert"),value("replace"),
                         value("remove"),value("scan")/1e6,sample(w,batch,"batch32")[1]])
    table(["位宽","后端","初建 ms","查 ns","插 ns","替换 ns","删 ns","整表 ms","32 项批 ns"],rows)
    rows=[]
    for w in (32,128):
        for n in (100000,1000000):
            for mode in ("hash","tree","trie"):
                _,r0,p0,r,p,rd,pd,_=sample(w,mode,"memory",n)
                rows.append([w,n,mode,(r-r0)/1024,(p-p0)/1024,(p-p0)*1024/n,(rd-r0)/1024,(pd-p0)/1024])
    table(["位宽","行数","后端","RSS 增量 MiB","PSS 增量 MiB","PSS B/项","删后 RSS 增量","删后 PSS 增量"],rows)
    print("## 前缀与公共读取")
    rows=[]
    for w in (32,128):
        for op in ("lpm","miss","default","parent","ancestors","desc"):
            rows.append([w,op,*[sample(w,"prefix",op,n)[1] for n in (1000,10000,100000,1000000)],
                         sample(w,"prefix",op)[2]/1e6])
    table(["位宽","操作","1K ns","10K ns","100K ns","1M ns","1M 百万次/s"],rows)
    table(["位宽","原生 ns","ReadHandle ns","Reader ns","PrefixReader LPM ns","OrderedReader seek ns","Resync ms"],
          [[w,sample(w,"prefix","native")[1],sample(w,"generic","handle")[1],sample(w,"prefix","public")[1],
            sample(w,"prefix","public-lpm")[1],sample(w,"ord-trie","ordered-seek")[1],sample(w,"prefix","resync")[1]/1e6]
           for w in (32,128)])
    print("## 百万项有序查询")
    rows=[]
    for w in (32,128):
        for mode in ("ord-tree","ord-trie"):
            for pos in ("head","mid","tail","deleted"):
                rows.append([w,mode,pos,*[sample(w,mode,f"{op}-{pos}")[1] for op in ("seek","next")],
                             *[sample(w,mode,f"{op}-{pos}-{size}")[1] for op in ("page","sub") for size in (64,256,1024)]])
    table(["位宽","后端","位置","Seek","Next","页64","页256","页1024","子64","子256","子1024"],rows)
    print("## 批写并发")
    rows=[]
    for w,n,mode,dist,op in sorted(data):
        if w=="load" and op=="write":
            def load(name):
                return data[w,n,mode,dist,name]
            rows.append([n,mode,load("consumer")[2],load("write")[2],*load("wait")[3:7],
                         load("read-held")[5] if mode!="sub" else "—",load("write")[-1]])
    table(["读者","类型","读或交付/s","批/s","等待 P50","P95","P99","P99.9","读锁 P99","进程 CPU %"],rows)
    print("## 历史对照")
    rows=[]
    for dist in ("hash","tree"):
        for mode in ("A","B"):
            rows.append([dist,mode,*[sample("control",mode,op,100000,dist)[1] for op in
                                     ("build","get","insert","update","remove","batch32","iterate")]])
    table(["后端","版本","建 ns/项","查","插","改","删","批32","整表"],rows)


def soak():
    for mode in ("current","multi"):
        text=(out/f"soak-{mode}.log").read_text()
        print("##",mode)
        rows=[]
        for line in text.splitlines():
            if line.startswith("PASS"):
                m=dict(re.findall(r"(\w+)=(\w+)",line))
                rows.append([line.split()[1],m["ms"],m["batches"],m["mutations"],m["version"],m["rows"],
                             m.get("inferred_nodes","—"),m.get("deliveries","—"),m["resync"]])
        table(["表","ms","批","写操作","版本","行","推算节点","交付","循环 Resync"],rows)
        samples=[dict((k,int(v)) for k,v in re.findall(r"(\w+)=(\d+)",l)) for l in text.splitlines() if l.startswith("ms=")]
        first,last=samples[0],samples[-1]
        ticks=int((out/"clk-tck").read_text())
        print(f'平均进程 CPU {100000*(last["ticks"]-first["ticks"])/ticks/last["ms"]:.2f}%。')
        table(["指标","开始","峰值","结束"],[[k,first[k],max(s[k] for s in samples),last[k]]
                                           for k in ("rss","pss","threads","fd","tasks")])
        print(next(l for l in text.splitlines() if l.startswith("runtime dropped")))


if sys.argv[2]=="perf":
    perf()
else:
    soak()
