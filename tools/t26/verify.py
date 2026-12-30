"""Render V1–V54 from the supplied run, never from previous reports."""
from pathlib import Path
import csv
import json
import re
import subprocess as sp
import sys

root = Path(sys.argv[1])
base = "6825b0015cd94ca8fb52a2b1b67381f83ebfde8a"
rows = {}


def read(name):
    path = root / name
    return path.read_text() if path.is_file() else ""


def git(*args):
    return sp.call(["git", *args], stdout=sp.DEVNULL) == 0


def receipt(name, branch):
    data = json.loads(read(name + ".json") or "{}")
    jobs = data.get("jobs", [])
    sha = data.get("commit", "")
    if not sha or data.get("branch") != branch:
        return False
    if branch == "rs-t26":
        if not git("merge-base", "--is-ancestor", base, sha) or not git(
                "diff", "--quiet", sha, "--", "crates", "products", "Cargo.*",
                "tools/t26/*.rs", ".github/workflows"):
            return False
        for job in jobs:
            arch = "arm64" if "-arm" in job["name"] else "x86_64"
            if read(arch + "/job-id").strip() != str(job["id"]):
                return False
    elif sha != base:
        return False
    return (sorted(j["name"] for j in jobs) ==
            ["verify (ubuntu-24.04)", "verify (ubuntu-24.04-arm)"] and
            all(j["conclusion"] == "success" and j["steps"] and
                all(s["conclusion"] == "success" for s in j["steps"]) for j in jobs))


def add(ids, cmd, evidence, passed):
    for i in ids:
        assert i not in rows
        rows[i] = (cmd, evidence, "PASS" if passed else "NOT VERIFIED")


add([1], "git merge-base --is-ancestor 65b520b 6825b00 + tools/t23/ci.py",
    "ff.txt, base.json, main.json", receipt("base", "rs-t25") and
    receipt("main", "main") and base in read("ff.txt") and
    git("merge-base", "--is-ancestor", "65b520b", base))
for case, ids in [
    ("actual_preimage_and_rule_recheck", [2, 19]),
    ("images_and_inverse", [3, 4, 5, 6, 7, 15, 16, 17, 18, 20, 21, 22, 25]),
    ("startup_is_exclusive_and_save_is_silent", [8, 30, 40]),
    ("limits_and_gap", [9, 10, 11, 12, 23]),
    ("linearized_inverse", [13, 24]),
    ("panic_during_registration", [14]),
    ("independent_centers_and_read_scope", [26]),
    ("patricia", [27]),
    ("save_failures_and_order", [29, 31, 32, 33, 34, 35, 41]),
    ("startup_rejection", [37, 38, 39]),
    ("million_incremental", [43]),
    ("evicted_values_are_released", [44]),
]:
    file = "public.log" if case in ("actual_preimage_and_rule_recheck",
        "startup_is_exclusive_and_save_is_silent", "evicted_values_are_released") else "tests.log"
    log = read(file)
    ok = "test result: ok." in log and case + " ... ok" in log
    if 14 in ids:
        ok = ok and "images_and_inverse ... ok" in log and "parked_faults ... ok" in log
    if 43 in ids:
        ok = ok and "million get=7 writes=4 iterations=0" in log
    add(ids, "scripts/t26.sh check · " + case, file, ok)
add([28, 36, 42], "scripts/t26.sh check · example t26", "example.log",
    "restored version 4" in read("example.log"))
raw = list(csv.reader(read("raw.csv").splitlines()))
pair = list(csv.reader(read("pair.csv").splitlines()))
add([45], "scripts/t26.sh pair", "pair.csv, pair-summary.csv",
    len(pair) == 192 and all(sum(r[:2] == [str(i), rev] for r in pair) == 24
    for i in range(4) for rev in ("t25", "t26")) and len(read("pair-summary.csv").splitlines()) == 144)
add([46], "scripts/t26.sh perf", "raw.csv, raw-summary.csv",
    len(raw) == 1068 and all(sum(r[7] == op for r in raw) == count
    for op, count in (("rollback", 448), ("merge", 4), ("noop", 4), ("gap", 4))))
add([47], "scripts/t26.sh perf", "raw.csv, raw-summary.csv",
    sum(r[0] == "DISK" for r in raw) == 16 and sum(r[7] == "save_writer" for r in raw) == 16
    and len(read("raw-summary.csv").splitlines()) == 801)
for i, mode in enumerate(("current", "multi"), 48):
    log = read(mode + ".log")
    samples = re.findall(r"seconds=([\d.]+).*threads=(\d+) fd=(\d+) live=(\d+)", log)
    # A joined OS thread may still be listed briefly in procfs. In that
    # case require independent evidence of teardown as well as bounded counts.
    pid = re.search(r"/proc/(\d+)/environ MODE=" + mode, read("threads-map.log"))
    exited = pid and f" {pid[1]} []" in read("threads.log")
    stable = samples and max(int(s[1]) for s in samples) <= int(samples[0][1]) + 1
    add([i], "scripts/t26.sh soak · " + mode, mode + ".log, threads.log",
        samples and float(samples[-1][0]) >= 600 and samples[-1][3] == "0"
        and samples[0][2] == samples[-1][2] and stable
        and (samples[0][1] == samples[-1][1] or exited) and log.count("converged=true") == 2
        and "test result: ok. 1 passed" in log and "injected=" in log)

legacy = "legacy/history/"
results = read(legacy + "results").splitlines()


def passed(names):
    return all("PASS " + name in results for name in names.split())


def legacy_soak(t, mode):
    log = read(f"t{t}/{mode}.log")
    match = re.search(r"test result: ok[.] 1 passed.*finished in ([0-9.]+)s", log)
    return match and float(match[1]) >= 600


soaked = all(legacy_soak(t, mode) for t in (23, 24, 25) for mode in ("current", "multi"))
workspace = read(legacy + "verify.log")
add([50], "scripts/t26.sh regression + legacy-soak", "legacy/history/verify.log, t23–25/",
    passed("verify capabilities public-release benchmarks") and soaked and
    "Verification complete" in workspace and "PASS cargo fmt --all -- --check" in workspace and
    all(f"cargo test --workspace{features}{profile} --locked" in workspace
        for features in ("", " --all-features") for profile in ("", " --release")) and
    all(f"PASS cargo clippy --workspace --all-targets{features} --locked -- -D warnings" in workspace
        for features in ("", " --all-features")) and
    all("test result: ok" in read(legacy + f) for f in ("nodes.log", "faults.log")) and
    all(len(read(path + ".csv").splitlines()) == n for path, n in [
        ("legacy/t23/perf", 704), ("legacy/t24/perf", 448), ("t25/perf", 340),
        ("t25/pair", 68), ("t25/memory", 40), ("t25/latency", 4), ("t25/isolated", 12)]))
add([51], "scripts/t26.sh regression · t18-build.py", "legacy/history/selections.log, trees/",
    passed("selections") and len(list((root / legacy / "trees").glob("*.tree"))) == 16)
add([52], "scripts/t26.sh regression · t19-regression.sh", "legacy/history/results, topology.log, archive.log",
    passed("linux interface route forwarding management check-forwarding check-management router "
           "topology runtime-current runtime-1 runtime-2 runtime-4 runtime-auto startup archive")
    and "PASS M2" in read(legacy + "topology.log") and "PASS T16 archive" in read(legacy + "archive.log"))
add([53], "GitHub Actions Verify · tools/t23/ci.py", "rs-t26.json, arm64/, x86_64/",
    receipt("rs-t26", "rs-t26") and all(len(read(arch + "/" + f + ".csv").splitlines()) == n
    for arch in ("arm64", "x86_64") for f, n in (("pair", 192), ("raw", 1068))))
add([54], "scripts/t26.sh check + verify", "api.log, public.log, docs/reports/",
    read("api.log").count("PASS ") == 9 and "no_nested_disk_operations ... ok" in read("public.log")
    and git("diff", "--quiet", base, "--", "Cargo.*", "crates/platform/Cargo.toml",
            "crates/platform/src/data", "crates/contract", "crates/model", "crates/network",
            "crates/router", "crates/syscomp", "products")
    and all(Path(f"docs/reports/RS-T26-{s}.md").is_file() for s in
        "summary design history-report rollback-report persistence-report performance-report reliability-report known-limitations".split()))
names = """基线与快进 强类型历史 真实前后值 跨表记录 空及幂等 冲突及拒绝 补偿后无记录 关闭历史 事务上限 累计上限 淘汰边界 超限缺口 一致读 登记故障唤醒 单版本 多版本 同键合并 跨表回滚 重新校验 回滚补偿 新版本 记录与通知 不可达拒绝 并发顺序 现有候选 实例隔离 类型与存储 复杂键 一致保存 解耦 并发保存 保存与回滚 CRC及替换 写入故障 恢复 缺失文件 格式损坏 未知表及重复键 字段和外键 失败隔离 恢复版本 初始同步 百万增量 释放淘汰值 交替对照 回滚性能 文件性能 CurrentThread MultiThread 历史回归 独立构建 组网及旧恢复 双架构 交付边界""".split()
assert len(rows) == len(names) == 54
print("# RS-T26 自动验收\n")
print("从仓库根执行。证据路径相对 [RS-T26](evidence/RS-T26/)。历史回归原始目录打包于 legacy.tar.gz，复核前在证据目录解包。命令后的测试名用于定位。\n")
print("|编号|项目|命令|结果|证据|\n|---|---|---|---|---|")
for i, name in enumerate(names, 1):
    cmd, file, status = rows[i]
    print(f"|V{i}|{name}|`{cmd}`|{status}|{file}|")
sys.exit(any(row[2] != "PASS" for row in rows.values()))
