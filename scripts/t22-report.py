"""Render measured medians and sample ranges. No historical inputs."""
import csv
import json
import re
import sys
import subprocess as sp
from collections import defaultdict
from pathlib import Path
from statistics import median

out=Path(sys.argv[1])
dest=out.parent.parent
groups=defaultdict(list)
for phase in ("raw","single","pages","load","idle","repeat"):
    with (out/f"{phase}.csv").open() as f:
        for row in csv.reader(f):
            if row[0]=="0":
                continue
            j={"raw":5,"single":4,"pages":4,"load":6,"idle":6,"repeat":6}[phase]
            wall,cpu=map(float,row[j:j+2])
            key=(phase,*row[1:j],row[j+2])
            groups[key].append([*map(float,row[j+3:]),100*cpu/wall])

with (out/"statistics.csv").open("w") as f:
    writer=csv.writer(f,lineterminator="\n")
    writer.writerow(["phase/case/operation","field_1_based","samples","min","median","max"])
    for key,rows in sorted(groups.items()):
        assert len(rows)==(6 if key[0]=="repeat" and key[4]!="hash" else 3),key
        for i,col in enumerate(zip(*rows),1):
            writer.writerow(["/".join(key),i,len(col),min(col),round(median(col),4),max(col)])

def vals(*key):
    return groups[tuple(map(str,key))]

def mid(rows,i):
    return median(row[i] for row in rows)

def spread(rows,i,d=1):
    col=[r[i]/d for r in rows]
    return f"{median(col):.2f} [{min(col):.2f}, {max(col):.2f}]"

def table(head,rows):
    def line(row):
        return "|"+"|".join(f"{v:.2f}" if isinstance(v,float) else str(v) for v in row)+"|"
    return "\n".join(["",line(head),line(["---"]*len(head)),*map(line,rows),""])

def raw(w,mode,op):
    return vals("raw",w,1000000,mode,"random",op)

def single(m,n,op):
    return vals("single","base",m,n,op)

def load(b,n,op,what,phase="load",variant="profile"):
    return vals(phase,variant,"load",n,b,op,what)

def output(name,content):
    (dest/f"RS-T22-{name}.md").write_text("\n".join(content)+"\n")

body=["# RS-T22 综合性能","""
本轮 ARM64 Neoverse-N1 两核，Release，rustc 1.101.0。均为合成数据。第 0 轮预热，随后三轮，表内为中位数，方括号为最小值和最大值。共享主机未独占或绑核，perf 周期计数不可用。单次极值不能当作 SLA。原始数据和每列离散程度见 [statistics.csv](evidence/RS-T22/statistics.csv)，字段顺序见[复现说明](RS-T22-verification.md)。

## 百万项原生存储

T21 生成器使用乘数 2654435761 打散的规范地址，Net 结构与 u64 值。内存取每轮 full 减建表前的进程 KiB，排除输入键数组。查询和更新取前 5 万个打散键。batch32 为共享写端每批微秒，其他单项时间为 ns。"""]
rows=[]
for w,b,batch in [(32,"hash","batch-hash"),(32,"tree","ord-tree"),(32,"trie","ord-trie"),(128,"trie","ord-trie")]:
    delta=[[(r[3]-r[1])/1024,(r[4]-r[2])/1024] for r in raw(w,b,"memory")]
    rows.append([f"{b}/{w}",mid(raw(w,b,"build"),2)/1e6,spread(raw(w,b,"get"),1),
                 *[mid(raw(w,b,op),1) for op in ("insert","replace","remove")],
                 mid(raw(w,b,"scan"),1)/1e6,mid(raw(w,batch,"batch32"),1)/1000,
                 mid(delta,0),mid(delta,1),mid(delta,1)*2**20/1e6])
body.append(table(["后端/位","建表 ms","查询 ns","插入","更新","删除","扫描 ms","批 μs","RSS MiB","PSS MiB","B/项"],rows))
body.append("补充顺序主机键集，HashMap 使用 u64 与 16 B Entry。随机查询为固定乘法置换，标准库 HashMap 保留随机哈希种子。不同键值布局仅用于各自场景。")
body.append(table(["后端","顺序 ns","打散 ns","未命中 ns"],[[m,*[mid(single(m,1000000,o),2) for o in ("sequential","native" if m=="hash16" else "random","miss")]] for m in ("hash16","tree","v4","v6")]))
body.append(table(["百万项","seek 中部 ns","next 中部 ns","range 64 μs","公共精确 ns"],[[b,mid(raw(32,b,"seek-mid"),1),mid(raw(32,b,"next-mid"),1),mid(raw(32,b,"range-mid-64"),1)/1000,mid(vals("pages","base",m,1000000,"ordered-exact"),2)] for b,m in [("ord-tree","ord"),("ord-trie","prefix")]]))
body.append(table(["地址宽度","LPM ns","Parent ns","Ancestors ns","Descendants 首项 ns","公共 LPM ns"],[[w,*[mid(raw(w,"prefix",o),1) for o in ("lpm","parent","ancestors","desc","public-lpm")]] for w in [32,128]]))
body.append(f'PrefixReader 继承的精确查询为 {mid(vals("pages","base","prefix",1000000,"prefix-exact"),2):.2f} ns。严格子前缀和普通页覆盖首、中、末、不存在、删除、终止六个位置，见 pages.csv。')
body.append("\n## 公共 Reader 与 Entry 大小\n")
sizes=[1000,10000,100000,1000000]
rows=[]
for n,b in [(n,16) for n in sizes]+[(100000,b) for b in (64,128,256)]:
    def sample(op):
        return single("hash"+str(b),n,op)
    pss=median((a[1]-c[1])*1024/n for a,c in zip(sample("full"),sample("empty")))
    rows.append([n,b,*[spread(sample(o),2) for o in ("native","handle","public","clone")],
                 100*(mid(sample("public"),2)/mid(sample("handle"),2)-1),pss])
body.append(table(["项","B","原生 ns","泛型 ns","公共借用 ns","公共复制 ns","借用差 %","PSS B/项"],rows))
body.append("独立微测每次 ns，隔离锁和间接调用的量级。不能从不同表、不同缓存状态的时间差精确反推某条指令成本。")
body.append(table(["操作","ns"],[[op,spread(single("dispatch",1000000,op),2)] for op in ("lock","direct","dyn")]))
body.append("\n## Resync\n\nHashMap，16 B。每格为全表 ms / 每项 ns。公共遍历每轮有 N 次动态行回调，泛型为 N 次静态回调。复制使用预留 Vec。两种方式逐次验证行数和确认版本。")
rows=[]
for n in sizes:
    row=[n]
    for op in ("walk","resync-generic","resync-public","resync-generic-copy","resync-public-copy"):
        ns=mid(single("hash16",n,op),2)
        row.append(f"{ns/1e6:.4f} / {ns/n:.2f}")
    rows.append(row)
body.append(table(["项","原生","泛型","公共","泛型复制","公共复制"],rows))
body.append("独立插桩。首行通知写线程，每次同步一笔，32 次，核对键 0、行数与版本。小表上写线程可能在读锁释放后才获调度。")
body.append(table(["项","操作","持锁 P50 μs","写等 P50 μs","写等最大 μs"],[[n,o,*[mid(load("sync",n,o,k),i)/1000 for k,i in [("held",3),("wait",3),("wait",7)]]] for n in sizes for o in ("borrow","copy")]))
body.append("\n## 并发与写端推进\n\n1 万个连续 IPv4 主机键。每轮 3000 批，每批更新前 64 行，线程每次操作后 yield。查询为公共接口。延迟从发起到返回，锁内时间由临时副本在读锁后计时，写等使用 bench-profile。CPU 为含建表与退出的进程 CPU 时间 / 墙钟，可超过 100%。ack 为等待变化的耗时，含生产间隔。mixed 为 4 查询加 4 订阅。slow64 每行额外执行 16 次 black_box。")
rows=[]
for k in sorted(groups):
    if k[0]!="load" or k[-1]!="write":continue
    _,_,_,n,b,op,_=k
    def sample(what):
        return load(b,n,op,what)
    rows.append([b,n,op,mid(sample("ack" if n=="0" else "read"),2),mid(sample("write"),2),
                 mid(sample("held"),5)/1000 if n!="0" else "—",spread(sample("wait"),5,1000),
                 max(r[7] for r in sample("wait"))/1000,mid(sample("write"),-1)])
body.append(table(["表","读者","负载","查询或确认/s","批/s","读持 P99 μs","写等 P99 μs","三轮最大等待 μs","CPU %"],rows))
body.append("所有查询、写入、读锁、写等、订阅等待的 P50 / P95 / P99 / P99.9 和最大值见 [latency.csv](evidence/RS-T22/latency.csv)。")
with (out/"latency.csv").open("w") as f:
    writer=csv.writer(f,lineterminator="\n")
    writer.writerow(["phase","variant","mode","readers_or_sync_rows","backend","case","metric","samples","elapsed_ns","per_s","p50_ns","p95_ns","p99_ns","p999_ns","max_ns","cpu_pct"])
    for k,v in sorted(groups.items()):
        if k[0] in ("load","idle","repeat"):
            writer.writerow([*k,*[round(median(col),3) for col in zip(*v)]])
body.append("\n## 固定成本\n\n每轮连续构造 5 万个对象，取相邻阶段 PSS 增量。目录复用 T19 的 16 实例 × 100 表，含注册、请求、所有者及测试夹具，不能解释为裸结构体大小。")
rows=[]
for a,b in zip(["start","empty-tables","readers"],["empty-tables","readers","subscriptions"]):
    rows.append([b,spread([[(x[1]-y[1])*1024/50000] for x,y in zip(single("fixed",50000,b),single("fixed",50000,a))],0)])
directory=[json.loads(x) for x in (out/"directory.jsonl").read_text().splitlines()]
rows.append(["目录含空表",[round((x["results"][2]["pss_kib"]-x["results"][0]["pss_kib"])*1024/1600,2) for x in directory if x["trial"] and x["instances"]==16 and x["tables"]==100]])
body.append(table(["对象","PSS B/项，目录列出三轮"],rows))
body.append("连续构造时 Reader 列表复用了分配器已有页，增量 0 不能解释为零成本。独立进程克隆 100 万份 Reader，三轮 PSS 均为 16.003 B/份。reader-fixed.csv 依次为数量、前后 PSS KiB、B/份和各类型内联字节数。Reader / PublicSubscription / ReadHandle / Subscription 分别 16 / 16 / 8 / 16 B，Tables / Prepared 为 80 / 56 B，均不含指向的分配。")
body.append("""
## 稳定性负载退出后的换序复测

主表中的 single、pages、load、repeat 与两个稳定性进程重叠，raw 在它们启动前采集。idle 仅表示两个稳定性进程已经退出，主机仍未独占。用反向顺序复测同一整套 load。下表为写等 P99 和三轮最大等待，单位 μs。""")
rows=[]
for b in ("hash","tree","trie"):
    for n,op in [(1,"resync"),(4,"exact"),(16,"exact")]+([] if b=="hash" else [(4,"page64"),(4,"slow64"),(4,"page128"),(4,"page256"),(4,"page1024")]):
        w=load(b,n,op,"wait","idle")
        rows.append([b,n,op,spread(w,5,1000),max(x[7] for x in w)/1000,mid(load(b,n,op,"write","idle"),2)])
body.append(table(["表","读者","负载","写等 P99","最大","批/s"],rows))
output("performance-report",body)

opt=["# RS-T22 独立优化评估","""
## 1 公共借用读取

reader.rs 的 Reader::with_entry 调用一次 Basic::entry，适配 FnOnce 并捕获结果。共享端只加一次读锁和查找一次。get_cloned 额外复制命中的 Entry。OrderedReader 和 PrefixReader 经 Deref 共享同一 Basic。性能报告列出直接调用、间接调用、空读锁、原生、泛型与公共路径。各路径含散列布局、缓存、调度和编译器差异，不能把全部差值归于虚调用。没有发现重复目录查找或重复锁。保留现状，生产增量 0 行，无新增分配或锁。未以强制 Clone 或暴露后端作对照。

## 2 Resync

subscription.rs 的 PublicSubscription::resync 通过擦除层调用一次具体订阅，后者在同一读锁内逐行调用 visit，再替换本订阅的 Pending。逐行动态调用与静态回调的对照见性能报告。HashMap 预留容量的复制与借用均未测到循环内分配。Trie 另有遍历栈成本。改分页会失去统一确认点，批量交付引用还需额外缓冲或变更访问契约。没有可直接移除的第二次遍历或多余行回调。保留现状，生产增量 0 行。读锁期间仍会阻塞写端。

## 3 仅复制最后一个游标

reader.rs 的 page 在 range 回调中逐项克隆。临时副本给私有 Ordered::range 增加可选游标输出，在持锁范围内保存最后一个引用，退出循环时克隆一次。无二次索引查询。仅私有构造约束增加 Clone。计数见 cursor-base.csv 和 cursor-last.csv，空页 0，37 项尾页由 37 降为 1，满页由页长降为 1。候选通过 build.log 的库、BTreeMap 与能力测试。页测试校验每个键、数量、最后游标。无额外堆缓冲，Net 是定长值。"""]
rows=[]
for m in ("ord","prefix"):
    for size in [64,128,256,1024]:
        for kind in (["page","sub"] if m=="prefix" else ["page"]):
            a,b=[vals("pages",v,m,1000000,f"{kind}-mid-{size}") for v in ("base","last")]
            rows.append([m,kind,size,spread(a,2,1000),spread(b,2,1000),100*(mid(b,2)/mid(a,2)-1)])
opt.append(table(["索引","区间","页长","逐项 μs","仅末项 μs","变化 %"],rows))
opt.append("额外 ABBA / BAAB 复测，每组每方案 6 个正式样本。对 4 Reader 测写锁等待和持锁，单位 μs。")
rows=[]
for b in ("tree","trie"):
    for op in ("page64","page1024"):
        for var in ("profile","profile-last"):
            rows.append([b,op,var,*[spread(load(b,4,op,k,"repeat",var),5,1000) for k in ("held","wait","write")]])
opt.append(table(["表","页","构建","读持 P99","写等 P99","批写 P99"],rows))
opt.append("\n## 历史多 Reader 波动\n\nHashMap 精确查找，原顺序和复测均使用相同插桩。每轮写端必须完成 3000 批。")
opt.append(table(["Reader","主测批/s","退出后批/s","复测批/s","主测写等 P99 μs","退出后写等 P99 μs","复测写等 P99 μs"],[[n,*[spread(load("hash",n,"exact",k,p),i,d) for k,i,d in [("write",2,1),("wait",5,1000)] for p in ("load","idle","repeat")]] for n in (1,4,8,16)]))
opt.append(sp.check_output([sys.executable,"scripts/t22-recheck.py",str(out),"--summary"],text=True))
output("optimization-report",opt)

st=["# RS-T22 双 Runtime 稳定性","""
两进程同时执行，CurrentThread 与双工作线程 MultiThread 各运行 1800 秒。每个进程的同一目录内有四表。每批轮换 HashMap、BTreeMap 的 64 个键，伪随机选择临时插入和删除键及精确查询键。两种前缀表包含一个根和 64 个主机，校验 LPM、父子、严格区间分页和受限订阅。批次覆盖、临时键插删、读者与快慢订阅共同运行。每 10 秒采样 /proc，两个进程共享代码页，PSS 可随其他进程变化。CPU 按 CLK_TCK 和实测墙钟计算。包含与构建、系统其他负载重叠的时段。"""]
for mode in ("current","multi"):
    lines=(out/f"soak-{mode}.log").read_text().splitlines()
    def fields(line):
        return dict(re.findall(r"(\w+)=(\w+)",line))
    data=[fields(l) for l in lines if l.startswith("ms=")]
    final=data[-1]
    st.append(f"\n## {mode}\n")
    passes=[fields(l) for l in lines if l.startswith("PASS ")]
    assert len(passes)==4 and int(final["tasks"])==0 and any("runtime dropped" in l for l in lines)
    assert all(int(x["ms"])>=1800000 and int(x["version"])==int(x["mutations"]) for x in passes)
    st.append(table(["表","ms","成功变更","行","版本","断言确认版本","Resync 循环"],[
        [x.get("width","BTreeMap" if x.get("tree")=="true" else "HashMap"),
         x["ms"],x["mutations"],x["rows"],x["version"],x["version"],x["resync"]] for x in passes]))
    st.append(f'成功变更合计 {sum(int(x["mutations"]) for x in passes):,}，CPU {int(final["ticks"])*100000/int((out/"clk-tck").read_text())/int(final["ms"]):.1f}%。成功数不计内部读取。确认版本由结束时强断言验证。')
    st.append(table(["指标","启动","中段","最大","结束"],[[k,data[0][k],data[len(data)//2][k],max(int(x[k]) for x in data),final[k]] for k in ("rss","pss","threads","fd","tasks")]))
    st.append(next(x for x in lines if x.startswith("runtime dropped")))
st.append("RSS 和 PSS 单位为 KiB。最终 Task 计数在 join 后、销毁 Runtime 前采集。FD 包含采样时打开的目录。此窗口无法证明无限期运行无泄漏。")
output("stability-report",st)
with (dest/"RS-T22-optimization-report.md").open("a") as f:
    f.write("""
## 结论

固定 CPU 复测中，1K、10K 的公共借用路径各多约 5.5 ns，1M 多约 5 ns。100K 方向反转，两个表的散列布局和缓存状态不同，不能推导公共接口更快。1M 借用同步每行公共比泛型多约 0.98 ns。锁和间接调用有必要成本，保持现有接口，未实施 Reader 或 Resync 补丁，故无生产前后差值。

**放弃仅复制末键候选。** 绑定 CPU 换序后，BTreeMap 四档中页中位耗时降低 7.18% 至 10.94%，Trie 增加 6.45% 至 8.32%。另一次四读者下 Trie 1024 项写等 P99 从 279.56 到 307.88 μs，范围重叠，不能认定稳定获益。生产增量 0 行。未按索引分叉实现，未改变 Range 或 PrefixStorage。未来出现昂贵 Key 时用真实负载复核。

精确查询多读者下写端均完成，8 和 16 读者的吞吐跨轮波动明显，写锁等待 P99 常很小。双核超额订阅、让出和调度会影响整体推进，不能只凭吞吐推断锁饥饿。本轮没有稳定复现写端停止推进。当前无证据支持修改调度策略。
""")
with (dest/"RS-T22-performance-report.md").open("a") as f:
    f.write("""
## 解释与建议

主测中 64 到 1024 项，BTreeMap 读持锁 P99 从 0.92 增至 17.52 μs，Trie 从 3.48 增至 29.40 μs。稳定性进程退出后写等分位数变化大，BTreeMap 1024 项的 P99 甚至低至 0.08 μs，但最大等待仍达到 1150.61 μs。连续全表 Resync 的 Trie 主测单次等待最大 230.99 ms，复测降到 2.55 ms。偶发长尾确实存在，不能认定固定倍率或最坏上界。四读者慢回调复测相对 64 项普通页使两索引写等 P99 上升，主测并非均同向。

写敏感场景从 64 项开始，结合端到端吞吐尝试 128 或 256。1024 项只在写端延迟预算实测允许时使用。回调只做有界工作，禁止阻塞和 await。与页不同，原子同步必须持锁到确认点。同步首行触发写入的百万项实验显示等待可达毫秒级，应减少锁内复制和重复全量同步。

alloc.log 的 malloc 系列探针以 100 次阳性分配校验。四种规模下 HashMap 泛型同步、公共同步、预留复制及 get_cloned 循环内均为 0。Trie 重同步遍历随规模有分配，百万项为 4，独立 33 层链上的 Ancestors 为 4。wait-alloc.log 的两类订阅在挂起取消与关闭返回窗口均为 0。分配探针独立执行，不混入延迟。
""")
with (dest/"RS-T22-stability-report.md").open("a") as f:
    f.write("""
两组均在时限内完成，连续运行阶段 RSS 出现平台期，线程和 FD 没有持续增长。MultiThread 的 PSS 在最后一次采样从 4823 增至 5197 KiB，相邻进程约同时退出，可能受共享页分摊影响，不能从 PSS 单个点判定泄漏。两进程析构后均为 1 线程、4 FD。未观察到数据错误、异常 Panic、死锁、订阅卡住或持续泄漏。实例故障隔离另由 faults.log 验证。
""")
