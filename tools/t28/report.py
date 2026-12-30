"""Strict ABBA / BAAB aggregation. Keep the measured rounds as well as ranges."""
import csv
import hashlib
import re
from collections import defaultdict
import json
from math import ceil
from pathlib import Path
from statistics import median
import sys

root=Path(sys.argv[1])
out=root/"perf"
sizes=(1000,10000,100000,1000000)
tables=("rib","fib")
runs=defaultdict(dict)
variants="AB"


def collect(case,n,op,label,trial,value):
    group=runs[case,n,op,label]
    assert trial not in group and value>=0,(case,n,op,label,trial,value)
    group[trial]=value


def data(file):
    return [json.loads(s[5:]) for s in file.read_text().splitlines() if s.startswith("DATA ")]


def csv_round(case,n,tag,trial,name):
    with (out/f"{name}-{trial}.csv").open() as f:
        values={k:int(x) for k,x in csv.reader(f)}
    assert values
    for k,x in values.items():
        collect(case,n,k,tag,trial,x)
    return values


def percentile(values,p):
    return sorted(values)[ceil(len(values)*p/100)-1]


assert (root/"order").read_text().splitlines()==[f"{t} {v}" for t in range(5)
    for v in ("BA" if t in (2,3) else "AB")]
digests={}
for t in range(5):
    for n in sizes:
        for table in tables:
            for v in variants:
                result=csv_round(table,n,v,t,f"{v}-{table}-{n}")
                assert result["checksum"]==n*0xa000000+n*(n-1)//2
            csv_round("index_"+table,n,"B",t,f"index-{table}-{n}")
    for kind in ("concurrent","locks"):
        csv_round(kind,10000,"B",t,kind)
    for n in sizes[:2]:
        for v in variants:
            for trace in (False,True):
                tag=v+("-trace" if trace else "")
                records=[r for r in data(out/f"{tag}-{n}-{t}.log") if "case" in r]
                assert [r["case"] for r in records]==["start"]+["cli"]*8+[
                    "delete","add","prepare","modify","down","up","stop"]
                digest=records[-1]["digest"]
                assert digests.setdefault(n,digest)==digest,(tag,n,t,digest)
                for r in records:
                    assert (r["tag"],r["trial"],r["n"])==(tag,t,n)
                    op=r["case"]
                    events=defaultdict(list)
                    for k,x in r.get("events",[]):
                        events[k].append(x)
                    if op=="cli":
                        table="rib" if "route" in r["cmd"] else "fib"
                        full="/" not in r["cmd"]
                        q=f"{table}_{'all' if full else 'exact'}_{r['clients']}"
                        assert len(r["samples"])==r["clients"]*(5 if trace else (10 if full else 32))
                        if trace:
                            for k in ["format"]+(["copy"] if full else [])+(["sort"] if full and v=="A" else []):
                                times=events[table+"_"+k]
                                assert len(times)==len(r["samples"]),(n,tag,t,q,k,len(times))
                                for p in (50,95,99):
                                    collect("cli",n,f"{q}_{k}_{p}",v,t,percentile(times,p))
                        else:
                            for field,values in zip(("query","execute","uds"),zip(*r["samples"]),strict=True):
                                for p in (50,95,99):
                                    collect("cli",n,f"{q}_{field}_{p}",v,t,percentile(values,p))
                        continue
                    if trace and op in ("add","delete","modify"):
                        for k in ["commit","calculate","publish","forward","confirm","add" if op!="delete" else "delete"]:
                            assert events[k],(tag,t,n,op,k)
                            collect("stages",n,op+"_"+k,v,t,sum(events[k]))
                    if not trace:
                        for k in {"start":["cli","running_us","rib_us","fib_us","Rss","Pss","cpu_s"],
                                  "stop":["ns"]}.get(op,["commit","rib","fib","confirmed","cpu_s","Rss","Pss"]):
                            collect("router",n,op+"_"+k,v,t,r[k])


def vs(case,n,op,v):
    d=runs[case,n,op,v]
    assert set(d)==set(range(5)),(case,n,op,v,d)
    return [d[t] for t in range(1,5)]


def fmt(case,n,op,tag="B",scale=1):
    a=[x/scale for x in vs(case,n,op,tag)]
    return f"{median(a):.4g} [{min(a):.4g}, {max(a):.4g}]"


with (root/"summary.csv").open("w") as f,(root/"regressions.csv").open("w") as g:
    w=csv.writer(f,lineterminator="\n")
    z=csv.writer(g,lineterminator="\n")
    w.writerow(["case","n","metric","build","round1","round2","round3","round4","median","min","max"])
    z.writerow(["case","n","metric","median_B_over_A","rounds_above_110pct"])
    for key in sorted(runs):
        a=vs(*key)
        w.writerow([*key,*a,median(a),min(a),max(a)])
        case,n,op,tag=key
        if tag=="B" and (case,n,op,"A") in runs:
            ref=vs(case,n,op,"A")
            if median(a)>1.1*median(ref)>0:
                z.writerow([case,n,op,round(median(a)/median(ref),3),sum(x>1.1*y for x,y in zip(a,ref))])


def row(*values):
    print("|"+"|".join(map(str,values))+"|")


def table(names):
    print()
    row(names)
    row(*(["---"]*(names.count("|")+1)))


print("""# RS-T28 性能与资源

A 为 aa357ea，B 为 3c27fc5。同一双核 ARM64 Linux 主机，锁定依赖，Release 编译。第 0 轮预热，四轮依次 AB、BA、BA、AB。方括号列出四轮最小值、最大值，中心值为中位数。主机、散列、背景负载和顺序见 A.host、B.host、load.log、order。每个内存样本独立启动，地址为连续 /32。分项原值见 [summary.csv](evidence/RS-T28/summary.csv)，各轮日志见[证据](evidence/RS-T28/)。

## Storage 和 Data Core

build 为构造真实行并插入空 Storage 的毫秒数。单条操作为 1000 次均值，精确点查为 20000 次均值，单位 ns。遍历、订阅恢复和 1000 键批量操作单位 ms。批量计时包含数据管理、版本和变化登记。RSS 和 PSS 是构建后进程值，单位 MiB，含分配器与程序。""")
for table_name in tables:
    print("\n### "+table_name.upper())
    table("行数|版本|构建|插入|更新|删除|精确|句柄精确|RSS|PSS")
    for n in sizes:
        for v in variants:
            row(n,v,fmt(table_name,n,"build",v,1e6),*(fmt(table_name,n,k,v) for k in
                ("insert","update","delete","exact","handle_exact")),*(fmt(table_name,n,k,v,1024) for k in ("full_Rss","full_Pss")))
    table("行数|版本|遍历|Resync|批插|批改|批删")
    for n in sizes:
        for v in variants:
            row(n,v,*(fmt(table_name,n,k,v,1e6) for k in ("walk","resync","batch_insert","batch_update","batch_delete")))

print("""
## 前缀与有序查询

原版没有相应索引。下表是 B 的公共读接口，单位 ns。命中为完整主机键，未命中在加入 /0 前测量。嵌套路径含 /0 与 /8 至 /31。""")
table("表|行数|命中|未命中|默认|嵌套|父级|祖先|Seek|Next")
for k in tables:
    for n in sizes:
        row(k,n,*(fmt("index_"+k,n,x) for x in "lpm_hit lpm_miss default nested parent ancestors seek next".split()))
print("\n分页单位 µs。每次验证顺序和末键，表尾从最后一页首键定位。1000 行请求 1024 行只返回剩余部分。")
table("表|行数|页宽|头|中|尾")
for k in tables:
    for n in sizes:
        for width in (64,256,1024):
            row(k,n,width,*(fmt("index_"+k,n,f"page_{pos}_{width}",scale=1000) for pos in ("head","mid","tail")))
print("\n百万行读写相遇，单位 ms。首个回调与预备好的写者会合，写者用时包括锁等待、调度及更新。全子树与有界页使用同一网络。")
table("表|子树|写者|64 行|写者|Resync|写者")
for k in tables:
    row(k,*(fmt("index_"+k,1000000,x,scale=1e6) for x in "descendants descendants_writer bounded bounded_writer resync resync_writer".split()))

print("""
## 并发

万行 RIB，2000 笔，每笔 16 个键。读者执行 LPM、256 行分页或独立订阅全量恢复。吞吐单位为行每秒，其余 µs。写入、读取来自普通构建。等待、持锁来自独立 bench-profile 构建，读锁计时从获得 guard 后到释放前。调度和探针本身会造成差异。""")
table("组合|行每秒|写 P50|写 P99|读 P50|读 P99|写锁等待 P99|写锁持有 P99|读锁平均")
for label in ("lpm_1","lpm_4","page_4","sub_4"):
    row(label,fmt("concurrent",10000,label+"_rows_s"),*(fmt("concurrent",10000,label+"_"+op,scale=1000) for op in
        ("writer_p50","writer_p99","read_p50","read_p99")),*(fmt("locks",10000,label+"_"+op,scale=1000) for op in
        ("wait_p99","held_p99","read_guard")))

print("""
## Linux 产品

M2 三路由器两主机，双 Worker，r1 启动恢复 n 条静态路由及两条直连。时间 ms。首次 RIB、FIB 是启动累计时间。增加和删除按提交至核对 Linux 路由计时。修改先配置第二个链路网段，再在一个事务内换网关。Down 和 Up 为接口管理状态切换。CPU 为启动以来的累计秒数。""")
table("行数|版本|CLI 可用|Running|RIB|FIB|删除|新增|修改|Down|Up|停止")
for n in sizes[:2]:
    for v in variants:
        row(n,v,fmt("router",n,"start_cli",v,1e6),*(fmt("router",n,"start_"+x+"_us",v,1000) for x in ("running","rib","fib")),
            *(fmt("router",n,x+"_confirmed",v,1e6) for x in ("delete","add","modify","down","up")),fmt("router",n,"stop_ns",v,1e6))
table("行数|版本|启动 RSS MiB|启动 PSS MiB|启动 CPU|恢复后 RSS|恢复后 PSS|恢复后 CPU")
for n in sizes[:2]:
    for v in variants:
        row(n,v,*(fmt("router",n,x+"_"+k,v,1 if k=="cpu_s" else 1024) for x in ("start","up") for k in ("Rss","Pss","cpu_s")))
print("\n分段诊断单位 µs。诊断副本在一次观测窗口内累加各阶段完成的调用。Forwarding 包含内核交互和最终确认，修改列的内核操作仅列 add。重叠阶段不能相加。")
table("行数|版本|操作|Commit|Route 计算|RIB 发布|Forwarding|内核操作|确认及 FIB 发布")
for n in sizes[:2]:
    for v in variants:
        for op in ("delete","add","modify"):
            row(n,v,op,*(fmt("stages",n,op+"_"+k,v,1000) for k in
                ("commit","calculate","publish","forward","delete" if op=="delete" else "add","confirm")))

print("""
## CLI

单位 µs。UDS 连接内从请求发送至完整 JSON 回复。精确查询每会话 32 次，全表每会话 10 次，按轮合并客户端样本取最近秩分位数。Query 包含报告读取和取数。诊断构建的复制列含遍历及 Vec 写入，格式化列含行渲染和拼接。单行克隆包含在 get，未把它当成全表复制。B 直接有序读取，无独立排序步骤。详细分位数见 CSV。""")
table("行数|版本|请求|会话|Query P50|复制 P50|排序 P50|格式化 P50|UDS P50|UDS P95|UDS P99")
for n in sizes[:2]:
    for v in variants:
        for q in ("rib_exact","fib_exact","rib_all","fib_all"):
            for c in (1,4):
                def cli(metric):
                    return fmt("cli",n,f"{q}_{c}_{metric}",v,1000)
                full=q.endswith("all")
                row(n,v,q,c,cli("query_50"),cli("copy_50") if full else "含于 get",
                    cli("sort_50") if full and v=="A" else "—",cli("format_50"),*(cli(f"uds_{p}") for p in (50,95,99)))

print("""
## 万路由换序复测

独立追加 BA、AB、AB、BA，使用相同未插桩产品与断言。单位 ms，另列中位数及范围，不并入原四轮。""")
table("版本|启动至 FIB|删除|新增|修改|Down|Up")
def digest_of(state):
    return hashlib.sha256(json.dumps(state,sort_keys=True).encode()).hexdigest()


reference=json.loads(next(line[10:] for line in (root/"reference.log").read_text().splitlines()
                          if line.startswith("REFERENCE ")))
assert digest_of(reference)==digests[10000]
for tag in variants:
    samples=defaultdict(list)
    for t in range(1,5):
        records={r["case"]:r for r in data(root/"repeat"/f"{tag}-10000-{t}.log") if "case" in r}
        log=(root/"repeat"/f"{tag}-10000-{t}.log").read_text()
        start_version=int(re.search(r"RIB sync=Ready version=(\d+)",log)[1])
        offset=start_version-10002
        expected=reference.copy()
        if offset:
            assert re.search(r"recoveries=[1-9]",log)
            print(f"\n{tag} 第 {t} 轮启动恢复后 RIB 版本增加 {offset}，保留计时。\n",file=sys.stderr)
            for key in ("version","rib_seen"):
                expected[key]+=offset
        assert records["stop"]["digest"]==digest_of(expected)
        samples["fib"].append(records["start"]["fib_us"]/1000)
        for op in ("delete","add","modify","down","up"):
            samples[op].append(records[op]["confirmed"]/1e6)
    row(tag,*(f"{median(a):.4g} [{min(a):.4g}, {max(a):.4g}]" for a in samples.values()))
print("""
首次未同步启动在 A 的 1K 场景等待超时。复现时静态路由全部确认，lan 有地址但 NO-CARRIER，启动日志仅记录 1001 行。脚本在计时前等待两条链路 state UP，仍要求首次确认 n+2 行。失败记录见 dev/first 和 dev/second。主测各规模正式与诊断样本的最终 RIB、FIB、失败、版本和内核状态经规范化后摘要一致。详细退化分析见[交付摘要](RS-T28-summary.md)。""")
