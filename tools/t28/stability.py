"""Validate the complete stress interval and generate the resource report."""
import json
from pathlib import Path
import re
from statistics import median
import sys

root=Path(sys.argv[1])
result={}


def span(values,limit):
    # Exclude the initial fill. Compare equal-length early/late windows.
    a=values[1:]
    assert len(a)>=15
    window=len(a)//4
    delta=median(a[-window:])-median(a[:window])
    assert delta<=limit,(limit,delta,values)
    return [min(a),max(a),delta]


for mode in ("current","2"):
    file=(root/f"network-{mode}.log").read_text()
    assert "Traceback" not in file and "panicked" not in file
    data=[json.loads(line[5:]) for line in file.splitlines() if line.startswith("DATA ")]
    assert [x["cycle"] for x in data if x.get("case")=="restart"]==list(range(1,51))
    assert file.count("r1 stopped SIGTERM")==51
    end=data[-1]
    assert end["case"]=="finish" and end["seconds"]>=600 and end["live"]==0
    rows=[r for r in data if r.get("case")=="sample"]
    assert len(rows)>=15 and rows[-1]["seconds"]>=550
    assert all(b["cycle"]>a["cycle"] for a,b in zip(rows,rows[1:]))
    net={k:span([r[k] for r in rows],d) for k,d in (("Rss",1024),("Pss",1024),("fd",1),("threads",1))}
    file=(root/f"memory-{mode}.log").read_text()
    assert file.strip().endswith(f"PASS {mode} 600 live=0")
    values=[list(map(int,m)) for m in re.findall(r"sample,(\d+),(\d+),(\d+),(\d+),(\d+)\nlive_Rss,(\d+)\nlive_Pss,(\d+)",file)]
    assert values[-1][0]>=600 and len(values)>=20
    assert all(b[1]>a[1] for a,b in zip(values,values[1:]))
    assert all(v[1]*32==v[2] and 0<=v[3]<=4096 for v in values)
    mem={k:span([v[i] for v in values],d) for k,i,d in (("Rss",5,1024),("Pss",6,1024),("fd",4,1))}
    result[mode]=dict(seconds=end["seconds"],cycles=end["cycles"],network=net,storage=mem,
                      batches=values[-1][1],version=values[-1][2],entries=values[-1][3],live=0)

(root/"stability.json").write_text(json.dumps(result,indent=2)+"\n")
print("""# RS-T28 稳定性

ARM64 上两种 Runtime 各执行一组内存和一组 M2 实验。四个进程组可同时运行，期间也有构建和功能回归。这些日志只用于检查正确性、恢复和资源趋势。性能测试另行串行执行。

|模式|组网秒数|组网循环|r1 正常重启|每表内存批次|最终版本|每表最终行数|退出任务|
|---|---:|---:|---:|---:|---:|---:|---:|""")
for mode,d in result.items():
    print(f"|{mode}|{d['seconds']:.3f}|{d['cycles']}|50|{d['batches']}|{d['version']}|{d['entries']}|0|")
print("""
内存组使用真实 Entry 和 Confirmed，后者由测试夹具产生。每批操作 32 个键，循环插入、更新和删除。每批核对两个独立订阅的版本和变化集合，每 64 批及退出前重新订阅并与 BTreeMap 参考序列逐行比较，核对所有现存键的 LPM。四个读任务持续交叉查询和翻页。Writer 退出后验证 Closed，等待读任务退出并在丢弃 Runtime 前检查存活数。节点结构另由 T21 的 inspect 及压缩删除测试检查。

每种模式用三台路由器和两台主机。启动 M2 后 r1 做 50 次正常停止和启动。每轮核对 socket 消失、剩余任务为零、关闭日志和协议 242 路由清空。随后至少 600 秒循环增加静态路由、关闭并恢复接口、删除静态路由。每轮按配置状态、RIB 版本、Forwarding 观察版本、内核路径和实际转发表核对，周期性验证双向 Ping。外部路由保留另见 comparison.log 与 config/history/topology.log。

## 资源

表内为去掉首个样本后的最小值至最大值，括号内是后四分之一与前四分之一采样中位数之差。RSS 和 PSS 单位 KiB。自动化检查的增长阈值为内存 1024 KiB、FD 及线程各 1。PSS 受进程间页面共享影响。内存组不单独采线程数。原始数据见 network-*.log 和 memory-*.log。

|模式|实验|RSS|PSS|FD|线程|
|---|---|---|---|---|---|""")
for mode,d in result.items():
    for group in ("network","storage"):
        def cell(k):
            if k not in d[group]:
                return "—"
            low,high,delta=d[group][k]
            return f"{low}–{high} ({delta:+g})"
        print("|"+"|".join([mode,group,*(cell(k) for k in ("Rss","Pss","fd","threads"))])+"|")
