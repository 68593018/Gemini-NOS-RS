"""Run a fresh matrix or summarize a separately collected evidence directory."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess as sp
import re
import sys

parser = argparse.ArgumentParser()
parser.add_argument("directory", type=Path)
parser.add_argument("--report", action="store_true", help="validate captured outputs only")
args = parser.parse_args()
out = args.directory.resolve()
assert Path.cwd() == Path(__file__).resolve().parents[1] and __debug__
out.mkdir(parents=True, exist_ok=args.report)
def source_hashes():
    files = sp.check_output(["git", "ls-files", "-co", "--exclude-standard", "--", "."], text=True)
    paths = sorted({Path(f) for f in files.splitlines() if Path(f).is_file()
                    and (f.endswith((".rs", ".toml", ".py", ".sh")) or f == "Cargo.lock")})
    return "".join(f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p}\n" for p in paths)


sources = out/"sources.sha256"
if sources.exists():
    assert sources.read_text() == source_hashes(), "sources differ from evidence"
else:
    sources.write_text(source_hashes())

steps = {
    "baseline.log": ["python3", "-Bu", "tests/baseline.py"],
    "workspace.log": ["bash", "tests/workspace.sh"],
    "build.log": ["python3", "-Bu", "tests/build.py"],
    "process.jsonl": ["python3", "-Bu", "tests/process.py", "100"],
    "stop.jsonl": ["python3", "-Bu", "tests/stop.py"],
    "performance.log": ["python3", "-Bu", "tests/performance.py", str(out)],
    "soak.jsonl": ["python3", "-Bu", "tests/process.py", "soak"],
    "regression.log": ["bash", "tests/regression.sh"],
}
failed = set()
for name, cmd in steps.items():
    if args.report:
        continue
    print(name, flush=True)
    with (out/name).open("w") as f:
        try:
            sp.run(cmd, stdout=f, stderr=sp.STDOUT, timeout=2400, check=True)
        except (sp.CalledProcessError, sp.TimeoutExpired) as err:
            print(err, file=f)
            failed.add(name)


def read(name):
    p = out/name
    return p.read_text() if p.exists() else ""


def rows(name):
    return [json.loads(line) for line in read(name).splitlines()]


def processes():
    data = rows("process.jsonl")
    assert len(data) == 406
    for mode in ["current", "multi-2"]:
        group = [r for r in data if r["mode"] == mode]
        assert sorted(r["failure"] for r in group if "failure" in r) == ["exit", "init", "start"]
        for product in ["edge", "full"]:
            runs = [r for r in group if r.get("name") == product]
            assert [r["iteration"] for r in runs] == list(range(100))
            for r in runs:
                assert ("SIGINT" if r["iteration"] % 2 else "SIGTERM") in r["log"]
                assert "joined lab-route" in r["log"]
                assert ("joined lab-forwarding" in r["log"]) == (product == "full")
    assert all("shutdown remaining=0 " in r["log"] for r in data)


def stopping():
    data = rows("stop.jsonl")
    assert len(data) == 8
    for mode in ["current", "multi-2"]:
        logs = {r["failure"]: r for r in data if r["mode"] == mode}
        assert logs["block"]["external_kill"] and not logs["block"]["cleanup"]
        assert "Cancelled" in logs["stall"]["log"]
        assert "injected panic" in logs["panic"]["log"]
        assert all("shutdown remaining=0 " in logs[k]["log"] for k in ["early","stall","panic"])


def sustained():
    with (out/"summary.log").open("w") as f:
        sp.run(["python3", "-B", "tests/summarize.py", str(out)], stdout=f, stderr=sp.STDOUT, check=True)


def perf():
    assert len(read("compare.csv").splitlines()) == 31
    assert len(read("bench.csv").splitlines()) == 35
    assert "PASS performance" in read("performance.log")
    assert float(re.search(r"cores=([0-9.]+)", read("parallel.log"))[1]) > 1.05


def ci():
    # Only an exact, clean source revision can inherit this workflow result.
    if sp.check_output(["git", "status", "--porcelain", "--", ".", ":(exclude)evidence"]):
        return "NOT VERIFIED"
    sha = sp.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    api = "https://api.github.com/repos/68593018/Gemini-NOS-RS/actions"
    def get(path):
        return json.loads(sp.check_output(["curl","-fsSL","--max-time","30",api+path]))
    runs = get(f"/workflows/rs-t17.yml/runs?head_sha={sha}")["workflow_runs"]
    if not runs or runs[0]["status"] != "completed":
        return "NOT VERIFIED"
    jobs = get(f"/runs/{runs[0]['id']}/jobs")["jobs"]
    (out/"ci.json").write_text(json.dumps(jobs, indent=2))
    assert {j["name"] for j in jobs} == {"prototype (ubuntu-24.04)", "prototype (ubuntu-24.04-arm)"}
    assert all(j["conclusion"] == "success" and j["head_sha"] == sha for j in jobs)
    return "PASS"


checks = {
    "baseline.log": ["PASS baseline"],
    "workspace.log": ["PASS workspace", "10 passed", "subscription_matches_m1 ... ok", "concurrent_resync_covers_every_version ... ok", "data::Boundaries", "data::OrderedRequest"],
    "build.log": ["PASS cargo matrix", "PASS metadata", "compiled []", "Missing", "lab-edge", "lab-full"],
    "process.jsonl": processes,
    "stop.jsonl": stopping,
    "performance.log": perf,
    "soak.jsonl": sustained,
    "regression.log": ["PASS M0-M2 local"],
}
status = {}
for name, check in checks.items():
    if not (out/name).exists():
        status[name] = "NOT VERIFIED"
        continue
    try:
        assert name not in failed
        if callable(check):
            check()
        else:
            for token in check:
                assert token in read(name), token
        status[name] = "PASS"
    except Exception as e:
        print(name, repr(e))
        status[name] = "FAIL"
try:
    status["CI"] = ci()
except sp.CalledProcessError:
    status["CI"] = "NOT VERIFIED"
except AssertionError:
    status["CI"] = "FAIL"

titles = """RS-T16 与生产完整性
独立工作区
Edge 装配
Full 装配
清单增删
裁剪
可选依赖与特性
别名
Workspace 依赖
目标平台条件
传递边界
重复 links 与非法元数据
确定性与增量
离线、Release、ThinLTO
构建工具运行期零依赖
强类型访问
重复表
缺失表
同名异型
能力不匹配
实例隔离
冻结与生命周期
唯一写与只读
私有数据
不可 Clone 的借用读取
Basic 与 Ordered
删除游标后分页
增量、溢出、Resync
取消与关闭
Init 和 Prepare 清理
部分 Start 清理
提前退出、错误与 Panic
停止顺序、信号、超时、Abort 和外部强杀
单线程、多线程
性能与资源
重复启停和持续运行
生产回归及本次双架构 CI""".splitlines()
groups = {
    "baseline.log": [1],
    "workspace.log": [2,10, *range(16,31)],
    "build.log": [*range(3,16), 30],
    "process.jsonl": [3,4,*range(30,37)],
    "stop.jsonl": [32,33],
    "performance.log": [34,35],
    "soak.jsonl": [36],
    "regression.log": [37],
    "CI": [37],
}
lines = ["|编号|验证|结果|证据|","|---|---|---|---|"]
for n, title in enumerate(titles,1):
    names = [name for name, cases in groups.items() if n in cases]
    result = max((status[name] for name in names),key=["PASS","NOT VERIFIED","FAIL"].index)
    refs = " ".join(f"[{name}]({name})" if name!="CI" else f"CI {status[name]}" for name in names)
    if n == 35:
        refs += " [三组对照](compare.csv) [资源开销](bench.csv) [多核](parallel.log)"
    if n == 36:
        refs += " [统计](summary.log)"
    lines.append(f"|V{n}|{title}|{result}|{refs}|")
assert len(lines)==39
assert sources.read_text() == source_hashes(), "sources changed during verification"
(out/"matrix.md").write_text("\n".join(lines)+"\n")
with (out/"SHA256SUMS").open("w") as f:
    for p in sorted(out.iterdir()):
        if p.is_file() and p.name != "SHA256SUMS":
            print(hashlib.sha256(p.read_bytes()).hexdigest(), p.name, sep="  ", file=f)
print(status)
sys.exit(1 if "FAIL" in status.values() else 2 if "NOT VERIFIED" in status.values() else 0)
