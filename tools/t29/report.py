"""Aggregate five measured pairs after a separate warmup. Preserve individual samples."""

import csv, sys, math
from statistics import median
from pathlib import Path
from collections import defaultdict
from parse import memory, records

root = Path(sys.argv[1])
raw = root / "perf"
data = defaultdict(list)


def add(domain, n, op, tag, metric, value):
    data[domain, n, op, tag, metric].append(value)


sizes = (1000, 10000, 100000, 1000000)
for i in range(6):
    for tag in "BA" if i % 2 == 0 else "AB":
        for n in sizes:
            rows = memory(raw / f"{tag}-mem-{n}-{i}")
            if tag == "B":
                for op, num in [
                    ("add", 1),
                    ("delete", 1),
                    ("modify", 1),
                    ("batch10", 10),
                    ("batch100", 100),
                    ("batch1000", 1000),
                    ("mixed", 1),
                ]:
                    r = rows[op]
                    assert r["compared"] == r["prefixes"] == num and r[
                        "candidates"
                    ] == (0 if op == "delete" else num), (op, r)
            if i:
                for op, metrics in rows.items():
                    for k, x in metrics.items():
                        add("mem", n, op, tag, k, x)
        for n in sizes[:2]:
            for trace in (False, True):
                binary = tag + ("-trace" if trace else "")
                net = records(raw / f"{binary}-net-{n}-{i}")
                assert [r["case"] for r in net] == ["start"] + ["cli"] * 8 + [
                    "delete",
                    "add",
                    "prepare",
                    "modify",
                    "down",
                    "up",
                    "stop",
                ]
                if not i:
                    continue
                for r in net:
                    op = r["case"]
                    if op == "cli":
                        if not trace:
                            for x in r["samples"]:
                                add(
                                    "cli",
                                    n,
                                    r["cmd"] + f" x{r['clients']}",
                                    tag,
                                    "uds",
                                    x[2],
                                )
                        continue
                    if trace:
                        stages = defaultdict(int)
                        for k, x in r.get("events", []):
                            stages[k] += x
                        for k, x in stages.items():
                            add("trace", n, op, tag, k, x)
                        if op in ("add", "delete", "modify"):
                            total = sum(
                                stages[k]
                                for k in (
                                    "locate",
                                    "calculate",
                                    "compare",
                                    "publish",
                                    "forward",
                                )
                            )
                            assert stages["forward"] and stages["published"] == 1, (
                                op,
                                stages,
                            )
                            add(
                                "trace",
                                n,
                                op,
                                tag,
                                "forward_pct",
                                100 * stages["forward"] / total,
                            )
                    else:
                        if op in ("down", "up", "prepare"):
                            # The legacy sampler timestamps status before it reads
                            # the route. Keep raw records, use the dedicated run below.
                            continue
                        for k in (
                            "rib",
                            "fib",
                            "confirmed",
                            "commit",
                            "rib_us",
                            "fib_us",
                            "cpu_s",
                            "Rss",
                            "Pss",
                        ):
                            if k in r:
                                add("linux", n, op, tag, k, r[k])
            extra = records(raw / f"{tag}-batch-{n}-{i}")
            assert len(extra) == 7 and len(extra[0]["samples"]) == 4
            if i:
                for r in extra:
                    if r["case"] == "mixed":
                        for client in r["samples"]:
                            assert len(client) == 64
                            for x in client:
                                add("cli", n, "mixed", tag, "uds", x)
                        op = "mixed"
                    else:
                        op = ("remove" if r["remove"] else "restore") + str(r["width"])
                    for k in ("rib", "fib", "confirmed", "commit"):
                        add("linux", n, op, tag, k, r[k])
for tag in "AB":
    for i in range(1, 5):
        cold = records(raw / f"{tag}-cold-{i}")
        assert len(cold) == 5
        for r in cold:
            for k in (
                "recoveries",
                "losses",
                "version",
                "fib_us",
                "enobufs",
                "checked_us",
                "retries",
            ):
                add("cold", 10000, "startup", tag, k, int(r[k]))
            add("cold", 10000, "startup", tag, "publications", len(r["batches"]))
for i in range(1, 6):
    for name in (
        "A-rib",
        "B-rib",
        "A-fib",
        "B-fib",
        "index-rib",
        "index-fib",
        "locks",
        "concurrent",
    ):
        with (root / "risk" / f"{name}-{i}.csv").open() as f:
            for k, x in csv.reader(f):
                add(
                    "risk",
                    10000 if name in ("locks", "concurrent") else 1000000,
                    name,
                    "T28",
                    k,
                    int(x),
                )


for i in range(6):
    for t in "AB":
        for n in sizes[:2]:
            observed = records(root / "links" / f"{t}-{n}-{i}")
            assert [r["case"] for r in observed] == ["down", "up"]
            for r in observed:
                assert r["tag"] == t and r["n"] == n and r["trial"] == i
                assert 0 < r["rib"] <= r["fib"] <= r["confirmed"]
                if i:
                    for k in ("rib", "fib", "confirmed"):
                        add("linux", n, r["case"], t, k, r[k])
with (root / "index_cost.csv").open() as src:
    for r in csv.DictReader(src):
        if int(r["round"]):
            add("index", int(r["n"]), "gateways", "B", "pss_kib", int(r["delta_kib"]))


def stats(xs):
    a = sorted(xs)
    return [
        len(a),
        median(a),
        a[math.ceil(0.95 * len(a)) - 1],
        a[math.ceil(0.99 * len(a)) - 1],
        a[-1],
    ]


with (root / "stats.csv").open("w") as f:
    w = csv.writer(f, lineterminator="\n")
    w.writerow("domain n operation build metric samples p50 p95 p99 max".split())
    for key in sorted(data):
        w.writerow([*key, *stats(data[key])])


def m(domain, n, op, tag, k):
    return median(data[domain, n, op, tag, k])


def row(*args):
    print(
        "|"
        + "|".join(f"{x:.5g}" if isinstance(x, float) else str(x) for x in args)
        + "|"
    )


def table(names):
    print()
    row(*names.split())
    row(*(["---"] * len(names.split())))


print("""# RS-T29 性能对照

同一主机 Release，第 0 轮预热，正式 AB、BA、AB、BA、AB。A 为审定 RS-T28，B 为 Route 增量实现。硬件、编译器、可执行文件散列、负载及测试顺序见 A.build、B.build、perf/host、perf/order。原始日志保留每次输入规模、计时及资源。分位数见 [stats.csv](evidence/RS-T29/stats.csv)。P50 为中位数，P95、P99 按最近秩，五轮的高分位均等于最大值。除 _us、CPU、内存和计数外原始计时为 ns。

## 内存 Route

真实 Manager 与订阅。单位 µs。内部为选路计算加差异比较，定位、apply_batch 和端到端另列。计时与计数在临时源码副本中插入。短操作会受时钟与日志影响。感知从触发至进入计算分支，配置扣除提交，含唤醒及接收代价。触发用系统时钟，阶段用单调时钟。比较计时包含一条计数输出。A 的 prefixes 为结果前缀数，未解析候选另计入 candidates。B 普通更新按实际重算前缀计。""")
table(
    "规模 操作 A内部 B内部 降幅% B感知 B定位 B选路 B比较 B发布 B候选 B前缀 B比较数 B发布数"
)
for n in sizes:
    for op in (
        "delete",
        "add",
        "modify",
        "batch10",
        "batch100",
        "batch1000",
        "mixed",
        "down",
        "up",
        "lost",
        "reachable",
        "build",
        "resync",
    ):

        def b(k):
            return m("mem", n, op, "B", k)

        old = m("mem", n, op, "A", "internal")
        row(
            n,
            op,
            old / 1e3,
            b("internal") / 1e3,
            100 * (1 - b("internal") / old),
            *(
                b(k) / 1e3 if ("mem", n, op, "B", k) in data else "—"
                for k in ("sense", "locate", "calculate", "compare", "publish")
            ),
            *(b(k) for k in ("candidates", "prefixes", "compared", "published")),
        )
print(
    "\n启动与修改后进程内存 MiB。PSS 增量含分配器和临时对象保留。CPU 为该事件前后进程时钟滴答差，短操作可为零。"
)
table("规模 操作 A耗时ms B耗时ms A_RSS B_RSS A_PSS B_PSS PSS增量 A_CPU B_CPU")
for n in sizes:
    for op in ("build", "modify", "resync"):

        def pair(k, scale):
            return [m("mem", n, op, t, k) / scale for t in "AB"]

        a, b = pair("pss", 1024)
        row(
            n,
            op,
            *pair("ns", 1e6),
            *pair("rss", 1024),
            a,
            b,
            b - a,
            *pair("cpu_ticks", 1),
        )
print(
    "\n独立进程保留输入键，按启动路径构造网关集合，取构造前后 PSS 差值。包含分配器保留页和排序临时内存，不能与上表直接相加。"
)
table("规模 网关集合PSS增量KiB")
for n in sizes:
    assert len(data["index", n, "gateways", "B", "pss_kib"]) == 5
    row(n, m("index", n, "gateways", "B", "pss_kib"))
print("""
## Linux 产品

双 Worker，M2 三路由器两主机。未插桩，单位 ms。通过 UDS 观察新配置及 Ready、RIB 和 Forwarding 已观察版本、所有权数量，再用 ip 核对内核数量及目标网关。轮询有采样误差，内核确认列还含启动 ip 和读取转发表。接口变更采用已有管理命令。原 T28 脚本在检查直连路由之前取状态时间戳，可能低估 Down/Up 至 RIB 的时间。保留原始日志，Down/Up 全部采用 links/ 的独立换序复测。复测保留第二网段和首条路由网关修改，查询目标静态路由确认撤销或恢复后才计 RIB，到 FIB 查询及同步版本核对完成才计 FIB。""")
table("规模 操作 A至RIB B至RIB A至FIB B至FIB A核对 B核对")
for n in sizes[:2]:
    for op in (
        "start",
        "delete",
        "add",
        "modify",
        "down",
        "up",
        "mixed",
        "remove10",
        "restore10",
        "remove100",
        "restore100",
        "remove1000",
        "restore1000",
    ):
        keys = ["rib_us", "fib_us"] if op == "start" else ["rib", "fib", "confirmed"]
        row(
            n,
            op,
            *(
                m("linux", n, op, t, k) / (1000 if op == "start" else 1e6)
                for k in keys
                for t in "AB"
            ),
            *(["—", "—"] if op == "start" else []),
        )
print("""
诊断副本阶段中位数，单位 µs。Forwarding 占比按每轮 Forwarding 累计时间除以其自身和定位、计算、比较、发布的累计时间之和，再取中位数。含快照、Netlink、回读和 FIB 确认，可能多次运行。各阶段可重叠，占比只描述所测工作量，不能解释为端到端串行时间比例。""")
table("规模 版本 操作 Commit 定位 计算 比较 发布 Forwarding 占比%")
for n in sizes[:2]:
    for t in "AB":
        for op in ("delete", "add", "modify"):
            row(
                n,
                t,
                op,
                *(
                    m("trace", n, op, t, k) / 1e3
                    for k in (
                        "commit",
                        "locate",
                        "calculate",
                        "compare",
                        "publish",
                        "forward",
                    )
                ),
                m("trace", n, op, t, "forward_pct"),
            )
print("\nCLI 四会话 UDS 含序列化，单位 µs。mixed 在删除另一前缀期间并发请求。")
table("规模 请求 A中位 B中位 A_P99 B_P99")
for n in sizes[:2]:
    for op in sorted(
        {
            k[2]
            for k in data
            if k[0] == "cli" and (k[2].endswith("x4") or k[2] == "mixed")
        }
    ):
        row(
            n,
            op,
            *(
                stats(data["cli", n, op, t, "uds"])[j] / 1e3
                for j in (1, 3)
                for t in "AB"
            ),
        )
print("""
## 冷启动专项

万路由，每版 4 组，每组独立启动 5 个进程，复用组内保存的配置和网络。独立诊断副本记录非空发布次数和版本。时间 ms。ENOBUFS 按可见日志或最后一次丢失原因计，不能推断精确事件总数。首次取产品 fib_us，核对从创建进程前至内核路由数、完整 FIB 行数和前后两次 Ready 状态及版本一致，含查询开销。初试 B 第 2 组首次就绪后出现 Lost，单次读取断言失败。保留 initial-cold，改进采样后两版全部重跑，表中只统计统一流程的 40 次启动。""")
table(
    "版本 次数 首次FIB中位 首次FIB最大 核对中位 核对最大 重试次数 恢复总数 最多发布 最高版本 ENOBUFS样本"
)
for t in "AB":

    def cold(k):
        return data["cold", 10000, "startup", t, k]

    times = cold("fib_us")
    row(
        t,
        len(times),
        median(times) / 1000,
        max(times) / 1000,
        median(cold("checked_us")) / 1000,
        max(cold("checked_us")) / 1000,
        sum(cold("retries")),
        sum(cold("recoveries")),
        max(cold("publications")),
        max(cold("version")),
        sum(cold("enobufs")),
    )
print("""
## 既有风险复测

沿用 RS-T28 的 A-storage（散列）、B-storage（Patricia）和 locks 诊断程序，二进制散列见 risk/binaries。独立复测通用存储与真实 Entry，和 Route 的 A/B 版本分开。精确查询 ns，遍历和写者耗时 ms。""")
table(
    "表 散列精确 Patricia精确 散列遍历 Patricia遍历 无界时写入 64行时写入 Resync时写入"
)
for table_name in ("rib", "fib"):
    row(
        table_name,
        *(
            m("risk", 1000000, t + "-" + table_name, "T28", k) / scale
            for k, scale in [("exact", 1), ("walk", 1e6)]
            for t in "AB"
        ),
        *(
            m("risk", 1000000, "index-" + table_name, "T28", k + "_writer") / 1e6
            for k in ("descendants", "bounded", "resync")
        ),
    )
print("\n万行表四读者，写入与等待 P99 单位 µs。")
table("场景 写入P99 锁等待P99")
for op in ("lpm_4", "page_4", "sub_4"):
    row(
        op,
        m("risk", 10000, "concurrent", "T28", op + "_writer_p99") / 1e3,
        m("risk", 10000, "locks", "T28", op + "_wait_p99") / 1e3,
    )
