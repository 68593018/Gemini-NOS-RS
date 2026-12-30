"""Recompute medians and extrema from three measured rounds. No prefilled timings."""
from collections import defaultdict
import csv
import json
from math import ceil
from pathlib import Path
from statistics import median
import sys

root=Path(sys.argv[1])
samples=defaultdict(lambda:defaultdict(list))
sizes=[1000,10000,100000,1000000]


def add(group,n,metric,r,x):
    samples[group,n,metric][int(r)].append(float(x))


def rows(file):
    with (root/file).open() as f:
        yield from csv.reader(f)


for n,r,*vals in rows("before/model.csv"):
    for name,x in zip("begin edit commit save startup bytes".split(),vals,strict=True):
        add("old",int(n),name,r,x)
for n in sizes:
    history=None
    for row in rows(f"model-{n}.csv"):
        if row[0]=="TIME":
            _,size,r,op,k,x=row
            assert int(size)==n
            add("new",n,op+"_"+k,r,x)
            history=k if op=="history300" else None
        else:
            _,stage,rss,pss,peak=row
            if stage=="history":
                stage+=history
            for name,value in [("rss",rss),("pss",pss),("peak",peak)]:
                add("memory",n,stage+"_"+name,r,value)
for r,rev,n,*values in rows("paired.csv"):
    for key,x in zip(("begin","commit","c99","rollback","r99"),values,strict=True):
        add(rev,int(n),key,r,x)
for file,tag in [("before/lab.log","before"),("lab.log","after"),("trace.log","probe"),("sessions.log","cli")]:
    for line in (root/file).read_text().splitlines():
        if not line.startswith("DATA "):
            continue
        rec=json.loads(line[5:])
        if "trial" not in rec:
            continue
        case=rec["case"]
        key=tag+rec.get("variant","")
        n,r=rec["n"],rec["trial"]
        if case=="sessions":
            raw=rec["samples"]
            for p in [50,95,99,100]:
                add(key,n,f"p{p}",r,raw[ceil(len(raw)*p/100)-1])
        if case=="query4":
            add(key,n,"query4_max",r,max(rec["ns"]))
        for name,val in rec.items():
            if isinstance(val,(float,int)) and name not in ("trial","n","at"):
                add(key,n,case+"_"+name,r,val)
        for name,val in rec.get("events",[]):
            # The MTU probe stops at kernel confirmation. An asynchronous
            # route recalculation may finish outside that observation window.
            if case=="trace_interface" and name in ("calculate","rib_publish"):
                continue
            add(key,n,case+"_"+name,r,val)


def values(group,n,name):
    data=samples[group,n,name]
    assert set(data)=={0,1,2,3},(group,n,name,list(data))
    return [median(data[i]) for i in (1,2,3)]


def fmt(group,n,name,scale=1):
    x=[v/scale for v in values(group,n,name)]
    return f"{median(x):.5g} [{min(x):.5g}, {max(x):.5g}]"


def table(header):
    print("\n|"+header+"|")
    print("|---|"+"---:|"*header.count("|"))


def row(*cols):
    print("|"+"|".join(map(str,cols))+"|")


for mode in ("current", "2"):
    for n in (1000, 10000):
        for event in ("commit", "register", "set_mtu"):
            values("probe"+mode,n,"trace_interface_"+event)


with (root/"summary.csv").open("w") as f:
    w=csv.writer(f,lineterminator="\n")
    w.writerow(["group","rows_or_clients","metric","round1","round2","round3","median","min","max"])
    for key in sorted(samples):
        x=values(*key)
        w.writerow([*key,*x,median(x),min(x),max(x)])
print("""# RS-T27 性能与资源

主环境为双核 ARM64 Linux，Release、锁定依赖。第 0 轮预热，第 1 至 3 轮统计。表中为中位数 [最小值, 最大值]。同一轮重复同类操作先取轮内中位数。完整数据见[汇总 CSV](evidence/RS-T27/summary.csv)及[原始记录](evidence/RS-T27/)。输入规模为每张表行数，百万档共两百万个配置对象。配置能力压测使用无 CLI 行数限制的内存实例。

## 旧聚合配置与实际业务表

旧版 4bd5b07 使用真实 Interfaces 和 Routes，Begin 克隆两张表，Commit 对全体校验。新版按 Key 编辑。下表单位 ns。新版 Begin 连续一万次取均值，旧版逐次计时。旧版更新 e0，新版单 Key 从修改至回滚使用 e0。旧版无历史，新的事务包含有界历史及一个接口订阅。不同探针的绝对值只能用于比较量级。""")
table("每表行数|旧 Begin|新 Begin|旧 Commit|新 Commit|新单键通知消费")
for n in sizes:
    row(n,fmt("old",n,"begin"),fmt("new",n,"begin10000_1",10000),fmt("old",n,"commit"),fmt("new",n,"commit_1"),fmt("new",n,"consume_1"))
print("""
## 各档有效变化

单位 µs。多版回滚合并两笔事务，恢复 K 个接口和一条路由。跨表 Commit 是第二笔，包含修改 e0 与删除一条路由。通知消费只计取批。单条静态路由以存在性表示，修改网关需删除旧 Key 并加入新 Key。""")
table("每表行数|接口 Key|编辑|提交|消费|多版回滚")
for n in sizes:
    for k in (1,10,100,1000):
        row(n,k,*(fmt("new",n,f"{op}_{k}",1000) for op in ("edit","commit","consume","multi_rollback")))
table("每表行数|新增路由|删路由和编辑接口|跨表提交|冲突|路由提交|单版回滚")
for n in sizes:
    row(n,*(fmt("new",n,op,1000) for op in ("add_route_1","delete_route_edit_port_2","cross_2","conflict_1","route_commit_1","single_rollback_1")))
print("""
## RS-T26 和 RS-T27 交替对照

同一 tools/t27/paired.rs 编入两个 Git 归档，轮换执行顺序。两个 BTreeMap 使用 Settings 和 (Prefix, IPv4) 组合键，关闭业务校验和订阅，保留 128 笔、10000 键历史。每轮 2000 次有效提交与反向提交，列出 P50 ns。P99 及 Begin 见 CSV。""")
table("每表行数|T26 Commit|T27 Commit|T26 Rollback|T27 Rollback")
for n in sizes:
    row(n,*(fmt(tag,n,op) for op in ("commit","rollback") for tag in ("t26","t27")))
print("""
## 持久化与显式同步

单位 ms。锁内时间从进入读作用域后开始到编码完整字节缓冲结束，含逐行回读。保存写盘已释放事务锁。Writer 为预先编辑好的一笔提交，Save 通过屏障同时开始并让写者短暂延后，Resync 由首行触发屏障。调度会影响等待时间。""")
table("每表行数|旧 Save|新 Save|锁内编码|并发 Writer|旧冷启|新冷启|Resync|Resync Writer")
for n in sizes:
    new=lambda op:fmt("new",n,f"{op}_{n if op in ('save','startup','resync','save_lock') else 1}",1e6)
    row(n,fmt("old",n,"save",1e6),new("save"),new("save_lock"),new("save_writer"),fmt("old",n,"startup",1e6),new("startup"),new("resync"),new("resync_writer"))
table("每表行数|保存前 RSS MiB|保存后 RSS|恢复后 RSS|恢复后 PSS|进程峰值 MiB")
for n in sizes:
    row(n,*(fmt("memory",n,x,1024) for x in ("before_save_rss","after_save_rss","after_load_rss","after_load_pss","after_load_peak")))
print("""
按规模独立进程。VmHWM 是进程截至当时的高水位，恢复时仍保留原实例。分配器可能复用已有页。下表为每批 300 笔、每笔 64 个接口变化，容量 4 和 128 分别保留 256 和 8192 个键次，均持续淘汰。RSS 为该档运行后的进程值，含先前工作集。""")
table("记录上限|每笔 µs|RSS MiB|PSS MiB")
for cap in (0,4,128):
    row(cap,fmt("new",1000,f"history300_{cap}",300000),*(fmt("memory",1000,f"history{cap}_{x}",1024) for x in ("rss","pss")))
print("""
## 产品 CLI 并发

每个会话使用真实 UDS，先争抢同一接口，然后各自对不同接口和路由做 20 次跨表编辑、提交和查询，最后带未提交编辑断开。吞吐量为每秒完成的组合操作数，计时包括连接和冲突阶段。分位数只统计组合操作，单位 ms。CPU 为路由器进程用户与内核时间之和，精度受系统 tick 约束。""")
table("会话|组合操作每秒|P50|P95|P99|最大|CPU 秒|RSS KiB|PSS KiB")
for n in (1,4,8,16):
    row(n,fmt("cli",n,"sessions_throughput"),*(fmt("cli",n,f"p{x}",1e6) for x in (50,95,99,100)),*(fmt("cli",n,"sessions_"+x) for x in ("cpu","Rss","Pss")))
print("""
## 真实组网

沿用 M2 拓扑，测量 r1 和对端链路。current 为单线程，2 为双 Worker。时间 ms。Running、FIB 为从产品启动起的累计时间。四查询为四个并发客户端点查的最慢一项。路由删除、添加和 MTU 列从发出 Commit 起至核对内核状态。""")
table("版本及模式|路由|Running|FIB|四查询|删除|添加|MTU")
for mode in ("current","2"):
    for n in (1000,10000):
        for tag in ("before","after"):
            key=tag+mode
            row(key,n,fmt(key,n,"startup_running_us",1000),fmt(key,n,"startup_fib_us",1000),*(fmt(key,n,x,1e6) for x in ("query4_max","delete_confirmed","insert_confirmed","interface_confirmed")))
print("""
## 路径拆分

以下为独立计时，单位 µs。请求、编辑、RIB 就绪、FIB 就绪来自无探针构建，提交引擎、通知登记、业务计算和 Linux Netlink 请求来自在 Git 归档副本中插入计时的诊断构建。登记包含在引擎耗时内，RIB 和 FIB 为自 Commit 请求起的累计观测，带轮询延迟。不同列不能相加。""")
table("模式|路由|操作|CLI Commit 往返|编辑服务端|提交引擎|通知登记|RIB 计算|Linux 操作|RIB 就绪|FIB 就绪")
for mode in ("current","2"):
    for n in (1000,10000):
        for op,syscall in (("insert","add"),("delete","delete")):
            plain=lambda x:fmt("after"+mode,n,op+"_"+x,1000)
            probe=lambda x:fmt("probe"+mode,n,"trace_"+op+"_"+x,1000)
            row(mode,n,op,plain("commit"),plain("edit_server"),probe("commit"),probe("register"),probe("calculate"),probe(syscall),plain("rib"),plain("fib"))
print("""
接口的 set_mtu、提交与通知见 summary.csv 的 trace_interface 各项。接口计时截至内核确认 MTU，异步路由重算可能尚未结束，其零散样本只保留在 trace.log。路由仍全量计算，Forwarding 保留路由转储和所有权核对。Linux 确认耗时包含业务队列、全量计算、内核请求和检测间隔。不能据此推断 Config Center 持锁时长。两种 CI 架构均执行一万行真实模型探针，作业日志按原始 TIME 与 MEM 行输出。""")
