"""Verify archived tests against Git. Final CI is necessarily checked after push."""

import csv, json, subprocess as sp, sys
from pathlib import Path
from parse import memory, records

root = Path(sys.argv[1])
docs = Path("docs/reports")
base = "aa117b2f0c52b0a2ae89e52ccdba64c823501813"
prev = "aa357ea622226428526f5c94fc42387854f57d43"


def git(*args):
    return sp.check_output(["git", *args], text=True).strip()


def text(file):
    f = root / file
    return f.read_text() if f.is_file() else ""


def has(file, *terms):
    s = text(file)
    return all(k in s for k in terms)


def same(*paths):
    return not git("diff", "--name-only", base, "--", *paths)


def receipt(file, branch, sha, arch):
    r = json.loads(text(file + ".json") or "{}")
    if r.get("commit") != sha or r.get("branch") != branch:
        return False
    jobs = [j for j in r.get("jobs", []) if j["name"] == f"verify ({arch})"]
    required = {
        "RS-T28 RIB and FIB Patricia verification",
        "M2 forwarding path and external ownership",
    }
    if branch == "rs-t29":
        required.add("RS-T29 incremental Route replay")
    return (
        len(jobs) == 1
        and jobs[0]["conclusion"] == "success"
        and required <= {s["name"] for s in jobs[0]["steps"]}
        and all(s["conclusion"] == "success" for s in jobs[0]["steps"])
    )


arches = ["ubuntu-24.04-arm", "ubuntu-24.04"]
rows = {}


def add(ids, ok, proof):
    for i in ids:
        assert i not in rows
        rows[i] = ("NOT VERIFIED" if ok is None else "PASS" if ok else "FAIL", proof)


add(
    [1],
    has("refs", prev + "\trefs/heads/main", base + "\trefs/heads/rs-t28")
    and has("merge", "Fast-forward")
    and has("after", base + "\trefs/heads/main")
    and all(
        receipt(f, b, base, a)
        for f, b in [("t28", "rs-t28"), ("main", "main")]
        for a in arches
    ),
    "refs、after、merge、t28.json、main.json",
)
add(
    [2],
    None
    if same(
        "docs/reports/RS-T27-closure.md", "docs/reports/RS-T28-known-limitations.md"
    )
    else False,
    "限制原文保留，CFG-L1～CFG-L8 正式逐号对照待核",
)
add(
    [3],
    "Route 增量计算" in Path("docs/development/roadmap.md").read_text(),
    "roadmap.md 及修改前审计",
)
baseline = git("rev-parse", "cb9d1a2")
code = git("rev-parse", "30f7e7b")
head = git("rev-parse", "HEAD")
add(
    [4],
    git("merge-base", baseline, code) == baseline
    and not git("diff", "--name-only", base, baseline, "--", "crates", "products")
    and all(
        has(f"before/A-mem-{n}-0", f"PASS scale {n}")
        for n in (1000, 10000, 100000, 1000000)
    )
    and "baseline.tar.gz"
    in git("ls-tree", "-r", "--name-only", baseline, "docs/reports/evidence/RS-T29"),
    "cb9d1a2、baseline.tar.gz",
)
for i, path in enumerate(
    [
        "crates/platform/src/data",
        "crates/platform/src/data/patricia.rs",
        "crates/platform/src/config",
        "crates/router/forwarding",
        "products",
    ],
    5,
):
    add([i], same(path), path + " 与 main 无差异")


def transcript(f):
    return [
        l for l in text(f).splitlines() if l.startswith(("SEED ", "EVENT ", "PASS "))
    ]


a, b = map(transcript, ["full-replay.log", "replay.log"])
replay = (
    a == b
    and len(a) == 1025
    and all(
        "incremental_replay ... ok" in text(f)
        for f in ("full-replay.log", "replay.log")
    )
)
add(
    [10, 11, 12, 13, 14, 15, 16, 17],
    replay and has("replay.log", "PASS 4 version=", "PASS 11 version="),
    "逐批重放 1～11、随机配置、溢出及原版记录",
)
add(
    [18, 19, 20, 21],
    replay
    and has("diff.log", "PASS down", "PASS up", "PASS secondary", "PASS recovered"),
    "重放 6～15、接口随机变化及 diff.log",
)
p = root / "perf"
stats = list(csv.DictReader(text("stats.csv").splitlines()))


def metric(group, n, op, tag, name):
    return next(
        float(r["p50"])
        for r in stats
        if (r["domain"], r["n"], r["operation"], r["build"], r["metric"])
        == (group, str(n), op, tag, name)
    )


sizes = (1000, 10000, 100000, 1000000)
sampled = bool(stats) and all(
    (p / f"{v}-mem-{n}-{i}").is_file() for v in "AB" for n in sizes for i in range(6)
)
if sampled:
    runs = [memory(p / f"B-mem-{n}-{i}") for n in sizes for i in range(6)]
    bounded = all(
        r[op]["full"] == 0
        and r[op]["prefixes"] == r[op]["compared"] == 1
        and r[op]["published"] == 1
        and r[op]["candidates"] == int(op != "delete")
        for r in runs
        for op in ("delete", "add", "modify", "mixed")
    )
else:
    bounded = None
add([22, 23], bounded, "所有规模和轮次 full、prefixes、compared 及 publish_delta 源码")
add(
    [24, 25, 28, 29],
    replay and text("diff.log").count("PASS ") == 14,
    "全量和增量逐批日志、512 批、14 个 M2 检查点",
)
add(
    [26],
    sampled
    and replay
    and all(r["resync"]["full"] == 1 and r["resync"]["published"] == 0 for r in runs),
    "2049 键配置溢出、慢订阅者、接口积压",
)
reg = "regression/"
hist = reg + "history/"
add(
    [27],
    has(reg + "product.log", "PASS cold boot", "PASS multi-version")
    and has(hist + "results", "PASS startup"),
    "product.log、startup.log",
)
add(
    [30, 35],
    sampled and all("rss" in r["modify"] and "cpu_ticks" in r["modify"] for r in runs),
    "perf/*-mem-*、stats.csv",
)
add(
    [31, 34],
    sampled
    and all(
        metric("cli", 10000, "mixed", t, "uds") > 0
        and metric("linux", 10000, "add", t, "confirmed") > 0
        for t in "AB"
    ),
    "Linux 10K、四会话 mixed、stats.csv",
)
add(
    [32],
    sampled
    and all(
        metric("mem", 10000, op, "B", "internal")
        <= 0.2 * metric("mem", 10000, op, "A", "internal")
        for op in ("delete", "modify", "add")
    ),
    "万路由三项计算加比较中位数降低至少 80%",
)
add(
    [33],
    sampled
    and all(
        r["batch" + str(n)]["compared"] == n for n in (10, 100, 1000) for r in runs
    ),
    "内存正常批量、Linux 256 键容量及超限恢复",
)
add(
    [36, 37],
    sampled
    and all(
        len(records(p / f"{t}-cold-{i}")) == 5
        and all(
            r["batches"] and "recoveries" in r and "enobufs" in r
            for r in records(p / f"{t}-cold-{i}")
        )
        for t in "AB"
        for i in range(1, 5)
    ),
    "perf/*-cold-*，每版 20 次",
)
add(
    [38],
    has(
        hist + "results",
        *["PASS runtime-" + m for m in ["current", "1", "2", "4", "auto"]],
    ),
    "runtime-*.log",
)
add(
    [39, 40, 41],
    sp.run(
        [sys.executable, "-B", "tools/t29/stability.py", str(root)],
        stdout=sp.DEVNULL,
        stderr=sp.DEVNULL,
    ).returncode
    == 0,
    "soak-current、soak-2、nos_lab.stop",
)
add(
    [42, 43],
    has(
        hist + "topology.log",
        "TCP verified",
        "UDP verified",
        "foreign retained",
        "ping both True",
    )
    and has("diff.log", "PASS foreign", "PASS failed", "PASS recovered"),
    "topology.log 及两个版本的 diff",
)
add(
    [44],
    has(reg + "result", "PASS")
    and text(hist + "results").count("PASS ") == 21
    and has(reg + "prefix", "5 passed")
    and has(reg + "clippy", "Finished"),
    "regression、21 组历史回归、prefix28",
)
for i, arch in enumerate(arches, 45):
    add(
        [i],
        receipt("final", "rs-t29", head, arch) if text("final.json") else None,
        arch + " final.json",
    )
add(
    [47],
    "RS-T29" in Path("docs/architecture/software-architecture.md").read_text()
    and all(
        (docs / f"RS-T29-{name}.md").is_file()
        for name in (
            "summary",
            "baseline-report",
            "incremental-design",
            "performance-report",
            "compatibility-report",
            "known-limitations",
            "stability-report",
        )
    ),
    "总体架构和专题报告",
)
evidence = docs / "evidence/RS-T29"
add(
    [48],
    sampled
    and has("stats.csv", "p50,p95,p99,max")
    and (evidence / "acceptance.tar.gz").is_file()
    and sp.run(
        ["sha256sum", "-c", "SHA256SUMS"], cwd=evidence, stdout=sp.DEVNULL
    ).returncode
    == 0,
    "SHA256SUMS、解包后 report.py 复算",
)
final = text("final.json")
add(
    [49],
    all(receipt("final", "rs-t29", head, arch) for arch in arches)
    and has("remote", head + "\trefs/heads/rs-t29", base + "\trefs/heads/main")
    if final
    else None,
    "remote 与 final.json 须匹配交付 HEAD",
)
add(
    [50],
    same(
        "Cargo.lock",
        "Cargo.toml",
        "crates/contract",
        "crates/network",
        "crates/model",
        "crates/syscomp",
        "crates/platform",
    )
    and not git("status", "--porcelain")
    if final
    else None,
    "交付检出干净，核对边界和依赖",
)
names = "合入 历史限制 规划 基线归档 DataCore Patricia ConfigCenter Forwarding Product 新增 删除 修改 多候选 备选 不可达 批量去重 无变化 接口状态 地址 删除重建 直连 不扫描 不复制 发布 版本 Resync Startup 逐批差分 随机差分 内存 产品 计算目标 批量性能 CLI 资源 冷启动 恢复次数 运行模式 长稳 百次启停 退出任务 M2 所有权 历史回归 ARM64 x86_64 文档 可复算 远端核对 边界".split()
assert len(names) == len(rows) == 50
print(
    "# RS-T29 验收矩阵\n\n推送后复核 final.json 和 remote。V2 未获正式编号原文前保持 NOT VERIFIED。\n\n|编号|内容|结论|证据|\n|---|---|---|---|"
)
for i, name in enumerate(names, 1):
    status, proof = rows[i]
    print(f"|V{i}|{name}|{status}|{proof}|")
sys.exit(
    1
    if any(s == "FAIL" for s, _ in rows.values())
    else 2
    if any(s == "NOT VERIFIED" for s, _ in rows.values())
    else 0
)
