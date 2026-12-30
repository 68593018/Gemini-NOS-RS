"""Generate the V1–V40 report from this checkout and its evidence."""
from pathlib import Path
import csv
import hashlib
import json
import re
import subprocess

reports = Path("docs/reports")
root = reports / "evidence/RS-T23"
base = "4887f818e710be31f4c679721ca69f8b28353397"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def read(name):
    return (root/name).read_text()


def receipt(name, branch, sha):
    data = json.loads(read(name + ".json"))
    assert data["branch"] == branch and data["commit"] == sha
    assert {j["name"] for j in data["jobs"]} == {
        "verify (ubuntu-24.04)", "verify (ubuntu-24.04-arm)"}
    for job in data["jobs"]:
        assert job["conclusion"] == "success"
        if branch == "rs-t23":
            steps = {s["name"] for s in job["steps"] if s["conclusion"] == "success"}
            assert {"RS-T23 configuration probes", "Run ./scripts/verify.sh",
                    "M2 forwarding path and external ownership",
                    "Product runtime modes", "Management CLI namespace integration"} <= steps
    return data["url"]


def soak(mode):
    log = read(mode+".log")
    assert "test result: ok. 1 passed" in log and "running_verified last=" in log
    totals = re.findall(r"candidates=(\d+) created=(\d+) edits=(\d+) cancelled=(\d+)", log)
    assert [int(row[0]) for row in totals] == [1,4,16,32]
    previous = 0
    for _,created,edits,cancelled in totals:
        assert int(created) > previous and created == cancelled and int(edits) == 3*int(created)
        previous = int(created)
    raw = re.findall(r"seconds=([\d.]+) Rss:\s+(\d+) kB Pss:\s+(\d+) kB user_ticks=(\d+) sys_ticks=(\d+) threads=(\d+) fd=(\d+) live=(\d+)",log)
    samples = [[float(t), *map(int, counters)] for t,*counters in raw]
    end = samples[-1]
    assert end[0] >= 600 and end[-1] == 0 and end[6] == samples[0][6]
    assert end[5] == samples[0][5] and len(samples) >= 40
    cpu = (end[3]+end[4])*100/int(read("clk-tck"))/end[0]
    def span(i):
        values = [s[i] for s in samples[1:]]
        return f"{min(values)}–{max(values)}"
    return f"|{mode}|{end[0]}|{created}|{edits}|{cancelled}|{cpu:.1f}%|{span(1)}|{span(2)}|{span(5)}|{span(6)}|{end[7]}|"


def audit():
    t22 = receipt("t22","rs-t22",base)
    main = receipt("main","main",base)
    code = json.loads(read("code.json"))["commit"]
    ci = receipt("code","rs-t23",code)
    git("merge-base","--is-ancestor","8202a49",base)
    git("merge-base","--is-ancestor",base,code)
    git("merge-base","--is-ancestor",code,"HEAD")
    assert read("remote.txt").count(base) == 2 and "Fast-forward" in read("ff.txt")
    changes = set(git("diff","--name-only",base,"--","crates","products","Cargo.toml","Cargo.lock").splitlines())
    assert changes == {"crates/platform/src/config/"+p for p in ["mod.rs","tables.rs","tables/tests.rs"]} | {"crates/platform/examples/t23.rs"}
    assert not git("diff",code,"--","crates","products",".github")
    src = Path("crates/platform/src/config/tables.rs")
    assert hashlib.sha256(src.read_bytes()).hexdigest() in read("host.log")
    assert "pub fn commit" not in src.read_text() and "pub fn writer" not in src.read_text()
    assert "PASS M2 2" in read("topology.log") and "PASS T16 archive" in read("startup.log")
    for line in (25,49):
        assert f"(line {line}) - compile fail ... ok" in read("platform-doc.log")
    assert "5 passed; 0 failed" in read("tests.log") and "3 passed; 0 failed" in read("doc.log")
    assert read("tests.log").count("get,iter,clone=(2, 0, 1)") == 4
    assert len(read("legacy.csv").splitlines()) == 16
    times = list(csv.reader(read("perf.csv").splitlines()))
    assert len({tuple(row[:-1]) for row in times if float(row[-1])>0}) == 704
    memory = list(csv.reader(read("memory.csv").splitlines()))
    assert len({tuple(row[:6]) for row in memory}) == 960
    for name in ["design","performance-report","known-limitations","summary"]:
        assert (reports/f"RS-T23-{name}.md").stat().st_size > 300
    assert "Undo" in (reports/"RS-T23-design.md").read_text()
    print(f"""# RS-T23 自动验收

[RS-T22]({t22})、[main]({main}) 与 [rs-t23 代码 CI]({ci}) 已按分支、SHA、原生作业核对。
代码版本 `{code}`。最终报告提交的独立 Run 由交付消息给出。
原始记录在 [evidence/RS-T23](evidence/RS-T23/)，包括 CI 作业与步骤回执。
两个本机 Release 稳定性进程并行运行，分别在约 150 秒的四阶段使用 1、4、16、32 个并发编辑者。
受控更新线程每次只修改 Ports 第一项，结束核对全部 1000 键、版本及隔离实例。
CPU 以单核 100% 计，内存、线程及 FD 范围排除启动瞬间。退出前采集 Tokio 存活任务。

|Runtime|秒|创建|有效编辑|取消|平均 CPU|RSS KiB|PSS KiB|线程|FD|最终 Task|
|---|---|---|---|---|---|---|---|---|---|---|
{soak("current")}
{soak("multi")}

|编号|验收项|结果|证据或测试名|
|---|---|---|---|""")
    groups = [
        ("ff.txt / t22.json / main.json", "基线及快进"),
        ("base.txt / legacy.csv", "旧源码与性能"),
        ("doc.log / tests.log", "强类型表"),
        ("merge_overlay_cancel", "HashMap BTreeMap 多表共存"),
        ("registration_and_validation / doc.log", "注册冻结 重复及类型错误 写权限隔离 跨实例"),
        ("bounded_work", "Begin零复制 Begin零扫描"),
        ("merge_overlay_cancel", "新增 修改 删除"),
        ("live_fallback_and_recapture", "首次原值 最终目标"),
        ("merge_overlay_cancel", "同键合并 无效消除 新增修改读取 删除过滤"),
        ("live_fallback_and_recapture", "读当前值 已编辑项隔离"),
        ("merge_overlay_cancel", "多Candidate"),
        ("owned_values_released_on_revert_cancel_and_drop", "取消及Drop"),
        ("registration_and_validation", "非法输入"),
        ("perf.csv / bounded_work", "百万Begin 百万单键 增量规模"),
        ("memory.csv / 引用计数", "内存复杂度"),
        ("current.log / multi.log", "并发 高频取消 CurrentThread600秒 MultiThread600秒"),
        ("code.json 作业步骤", "工作区及DataCore回归"),
        ("topology.log / startup.log / code.json", "M2组网与Startup"),
        ("verify.py / check-workspace.py", "架构与范围"),
        ("code.json", "双架构CI"),
        ("design.md 事务边界与公开入口检查", "后续事务边界"),
        ("verify.py 文件与样本核对", "交付完整性"),
    ]
    i=0
    for evidence,names in groups:
        for name in names.split():
            i+=1
            print(f"|V{i}|{name}|PASS|{evidence}|")
    assert i==40
    print("""
## 复现

在仓库根目录依次执行 scripts/t23.sh check、perf、soak、regression，各命令的第二参数指定输出目录。
基线脚本 baseline 需在基线工作树中携带 tools/t23/{standalone,legacy}.rs 和 scripts/t23.sh。
CI 回执由 python3 tools/t23/ci.py RUN BRANCH SHA 输出。性能报告由 python3 tools/t23/report.py docs/reports/evidence/RS-T23 生成。
python3 tools/t23/verify.py 验证已归档证据并输出本表。V37、V39 的自动化部分覆盖文件范围和接口，设计语义另经源码审阅。""")


audit()
