import sys, json
from pathlib import Path
from parse import memory, records

d = Path(sys.argv[1])
root = d / "before"
main = json.loads((d / "main.json").read_text())
print(f"""# RS-T29 修改前审计与基线

RS-T28 审核结论为 **CONDITIONAL READY**。核对远端 main aa357ea622226428526f5c94fc42387854f57d43、rs-t28 aa117b2f0c52b0a2ae89e52ccdba64c823501813 及 [分支双架构 CI](https://github.com/68593018/Gemini-NOS-RS/actions/runs/52754250810)，快进后 [main 双架构 CI]({main["url"]})。refs、after、merge、push、t28.json 和 main.json 见基线包。审定代码、测试副本和诊断副本均取自 aa117b2。

[路线图](../development/roadmap.md)建议先完成通用 Storage 与查询，再推进 Route 增量计算、Forwarding 增量确认和 Interface 增量同步。检索 Git 跟踪文件及历史未找到另行指定 RS-T29 的规划。保留 [RS-T28 限制](RS-T28-known-limitations.md)及此前全部未关闭事项。[配置专项](RS-T27-closure.md)已关闭，CFG-L1～CFG-L8 逐号原文 NOT VERIFIED。未修改原文或重新编号。

## 运行路径

1. ConfigSubscription.next_with 在配置读保护下按键访问当前值，refresh 更新 BTreeSet。首次及溢出走 resync。键含目的与网关，修改是不同键的删除和增加。当前未把受影响前缀传给计算层。
2. Interface 的 Changes 键被丢弃，仅标 dirty。Ready 时即使只有配置变化也调用 changes.resync，在读锁中复制每一行。恢复代变化先撤销。每次计算重新构造本地地址集合和直连路径集合，依次解析全部静态候选，构造完整 RIB 和决策树。BTree 集合维护排序，无额外显式排序。复杂选路在读取结束后执行。
3. Manager.publish 遍历旧表查删除，再遍历新表查更新，非空才 apply_batch，随后替换 published。空差异也更新状态。Forwarding 还会看到状态与订阅通知，重复触发的成本需分开观察。全量对账、内核确认和独立 FIB 保留。

## 单次摸底

内存为真实 Manager、Config、Interface、RIB，单线程运行。单位 µs，内层为计算与双向比较合计。2049 个新不可达键超过订阅容量 2048，触发 Resync。另含 4 线程点查与写入。1M 仅限内存。产品使用双 Worker、三路由器和两主机。全部为 Release，正式交替对照另见性能报告。""")
print(
    "|规模|新增|删除|修改|10|100|1000|Down|Up|失达|恢复|混合|启动|Resync|\n|---|"
    + "---|" * 13
)
for n in (1000, 10000, 100000, 1000000):
    rows = memory(root / f"A-mem-{n}-0")
    print(
        f"|{n}|"
        + "|".join(
            f"{rows[k]['internal'] / 1000:.3f}"
            for k in "add delete modify batch10 batch100 batch1000 down up lost reachable mixed build resync".split()
        )
        + "|"
    )
print(
    "\n产品耗时 ms，批量列为恢复指定数量路由并核对 Linux。\n\n|规模|启动至 FIB|新增|删除|修改|Down|Up|10|100|1000|混合写|\n|---|"
    + "---|" * 10
)
for n in (1000, 10000):
    r = {x["case"]: x for x in records(root / f"A-net-{n}-0")}
    b = records(root / f"A-batch-{n}-0")
    nums = (
        [r["start"]["fib_us"] * 1000]
        + [r[k]["confirmed"] for k in ("add", "delete", "modify", "down", "up")]
        + [x["confirmed"] for x in b if x["case"] == "batch" and not x["remove"]]
        + [b[0]["confirmed"]]
    )
    print(f"|{n}|" + "|".join(f"{v / 1e6:.3f}" for v in nums) + "|")
