"""Print the main Markdown tables from metrics.csv. Latencies default to ms."""

import csv
import sys

with open(sys.argv[1]) as src:
    values = {(r["case"], r["metric"]): r for r in csv.DictReader(src)}


def cell(k, m, q="p50", scale=None):
    row = values[k, m]
    if scale is None:
        scale = {"us": 1000, "ns": 1e6}.get(row["unit"], 1)
    return f"{float(row[q]) / scale:.5g}"


def line(*fields):
    print("|" + "|".join(map(str, fields)) + "|")


def table(*fields):
    line(*fields)
    line(*["---"] * len(fields))


table(
    "场景",
    "模式",
    "RSS",
    "PSS",
    "HWM",
    "空载 %",
    "线程/FD/Task",
    "监听",
    "Interface",
    "RIB",
    "FIB",
    "停止",
)
for name in (
    "idle-B-0",
    "idle-B-1",
    "idle-B-1000",
    "route-B-1000",
    "idle-B-10000",
    "route-B-10000",
    "idle-B-16384",
    "route-B-16384",
    "ports-B-100",
    "ports-B-1000",
):
    for mode in ["current", "1", "2", "4", "auto"]:
        k = f"{name}/{mode}/boot"
        if (k, "Rss") in values:
            line(
                name,
                mode,
                *[cell(k, x) for x in ("Rss", "Pss", "hwm", "cpu")],
                "/".join(cell(k, x) for x in ("threads", "fd", "tasks")),
                *[cell(k, x + "_us") for x in ("listening", "interface", "rib", "fib")],
                "—"
                if name.startswith("ports")
                else cell(k.replace("/boot", "/exit"), "stop"),
            )
print()
table(
    "静态数",
    "操作",
    "Commit",
    "RIB",
    "FIB",
    "FIB 最大",
    "含内核核对",
    "刷新→发布前 µs",
    "累计发送应答 µs",
)
for n in (1000, 10000, 16384):
    for op in ("add", "delete", "mod1", "noop", "unrelated", "address"):
        k = f"route-B-{n}/2/{op}"
        t = k.replace("-B-", "-T-")
        line(
            n,
            op,
            *[cell(k, x) for x in ("commit", "rib", "fib")],
            cell(k, "fib", "max"),
            cell(k, "confirmed"),
            cell(t, "refresh_to_issued", scale=1000)
            if (t, "refresh_to_issued") in values
            else "—",
            cell(t, "trace_ack", scale=1000),
        )
print()
table(
    "操作",
    "含编辑复核",
    "Commit",
    "RIB",
    "FIB",
    "条/s",
    "诊断写数",
    "ACK ms",
    "ACK 占比 %",
    "ACK ops/s",
    "RIB/FIB 发布",
)
for width in (10, 100, 1000, 10000):
    for op in ("add", "del", "mod"):
        k = f"route-B-10000/2/{op}{width}"
        t = k.replace("-B-", "-T-")
        line(
            op + str(width),
            *[
                cell(k, x)
                for x in ("edit_check", "commit", "rib", "fib", "commit_to_fib_rate")
            ],
            *[
                cell(t, x)
                for x in ("trace_fw_writes", "trace_ack", "ack_share", "ack_rate")
            ],
            "/".join(cell(t, x + "_publications") for x in ("rib", "fib")),
        )
print()
table("路由", "事件", "提交或 ip", "Interface", "RIB", "FIB", "独立核对完成")
for n in (100, 1000, 10000):
    for op in ("admin-down", "admin-up", "link-down", "link-up"):
        k = f"route-B-{n}/2/{op}"
        line(
            n,
            op,
            *[cell(k, x) for x in ("submit", "interface", "rib", "fib", "confirmed")],
        )
print()
table(
    "模式",
    "Worker",
    "四点查 req/s",
    "四全读 req/s",
    "全读 CPU %",
    "切换",
    "单增 P99",
    "百增 P50",
    "并发增 P99",
    "全读 P99",
    "RSS",
)
for mode in ("current", "1", "2", "4", "auto"):
    k = f"runtime-B-10000/{mode}/"
    line(
        mode,
        cell(k + "boot", "workers"),
        cell(k + "rib-point4", "rate"),
        cell(k + "mix4", "rate"),
        cell(k + "mix4", "cpu"),
        cell(k + "mix4-cost", "switches"),
        cell(k + "solo-add1", "visible", "p99"),
        cell(k + "solo-add100", "visible"),
        cell(k + "P6-add", "visible", "p99"),
        cell(k + "mix4", "total", "p99"),
        cell(k + "mix4-cost", "Rss"),
    )
print()
table("类型", "会话", "req/s", "首帧", "完成", "P99", "峰值增量 KiB", "样本")
for cmd in (
    "rib-point",
    "fib-point",
    "rib-all",
    "fib-all",
    "if",
    "mix",
    "P8",
    "candidates",
    "report",
):
    for c in (
        [1, 4, 8, 16]
        if cmd not in ("mix", "P8", "candidates", "report")
        else [4, 8, 16]
        if cmd == "mix"
        else [""]
    ):
        k = f"runtime-B-10000/2/{cmd}{c}"
        line(
            cmd,
            c or (4 if cmd == "P8" else 1),
            *[cell(k, x) for x in ("rate", "first", "total")],
            cell(k, "total", "p99"),
            cell(k, "peak", "max"),
            values[k, "total"]["n"],
        )
print()
table(
    "侧",
    "提交",
    "状态请求合计",
    "剩余",
    "可见 P50",
    "可见 P99",
    "独立核对额外耗时",
    "调度等待总和",
)
for side in "ABC":
    k = f"aba/{side}/P6-add"
    line(
        side,
        *[cell(k, x) for x in ("commit", "status", "residual", "visible")],
        cell(k, "visible", "p99"),
        cell(k, "kernel_ns"),
        cell(f"aba/{side}/schedule", "sched_wait"),
    )
if ("core/1000", "exact") not in values:
    sys.exit()
print()
table(
    "条目",
    "散列读",
    "散列改",
    "Trie 精确",
    "LPM",
    "写 0/1/4 读者",
    "四读写 P99",
    "P5 写条/s",
    "P5 批写 P99",
)
for n in (1000, 10000, 100000, 1000000):
    k = f"core/{n}"
    line(
        n,
        *[cell(k, x, scale=1) for x in ("hash_get", "hash_update", "exact", "lpm")],
        "/".join(cell(k, "update" + c, scale=1) for c in "014"),
        cell(k, "update4", "p99", 1),
        cell(k, "P5_write"),
        cell(k, "P5_write_latency", "p99", 1),
    )
print()
table(
    "条目",
    "首/中/尾页 µs",
    "批 1K",
    "通知 µs",
    "同键 16 次 µs",
    "溢出重扫",
    "遍历期间写",
    "64 行期间写 µs",
)
for n in (1000, 10000, 100000, 1000000):
    k = f"core/{n}"
    line(
        n,
        "/".join(cell(k, x, scale=1000) for x in ("head", "mid", "tail")),
        cell(k, "batch1000"),
        cell(k, "notify1", scale=1000),
        cell(k, "notify16", scale=1000),
        cell(k, "resync"),
        cell(k, "descendants_writer"),
        cell(k, "bounded_writer", scale=1000),
    )
print()
table("条目", "构建", "候选复制", "Down", "Up", "失联", "恢复", "Resync")
for n in (10000, 100000, 1000000):
    line(
        n,
        *[
            cell(f"memory/{n}", x)
            for x in (
                "build",
                "candidates",
                "down",
                "up",
                "lost",
                "reachable",
                "resync",
            )
        ],
    )
