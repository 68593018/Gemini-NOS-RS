"""Render the acceptance index only from this run's files."""
import json
import re
import subprocess as sp
import sys
from pathlib import Path

root = Path(sys.argv[1])
base = "65b520b46460ae761715fa8d3c68af0aec776920"
def read(name):
    p = root/name
    return p.read_text() if p.is_file() else ""

def receipt(branch):
    data = json.loads(read(branch+".json") or "{}")
    jobs = data.get("jobs", [])
    if branch == "rs-t25":
        if not data or sp.call(["git","diff","--quiet",data["commit"],"--","crates","products","tools/t25/*.rs",".github/workflows"]):
            return False
    elif data.get("commit") != base:
        return False
    return (data["branch"] == branch and
            sorted(j["name"] for j in jobs)==["verify (ubuntu-24.04)","verify (ubuntu-24.04-arm)"] and
            all(j["conclusion"]=="success" and all(s["conclusion"]=="success" for s in j["steps"]) for j in jobs))

rows={}
def record(numbers,cmd,file,ok):
    for n in numbers:
        assert n not in rows
        rows[n]=(cmd,file,"PASS" if ok else "NOT VERIFIED")

record([1],"git merge-base --is-ancestor fdab5ba 65b520b + GitHub Actions","ff.txt, main.json, rs-t24.json",
       receipt("main") and receipt("rs-t24") and base in read("ff.txt") and not sp.call(["git","merge-base","--is-ancestor","fdab5ba",base]))
tests=read("tests.log")
for case, numbers in [
    ("merge_overflow_close",[2,6,7,8,9,10,11,20,21,22,24,25,26,27]),
    ("trie",[3]),("effective_only",[12,13,14,15,16,31]),
    ("parked_faults",[17,33,34]),("concurrent_registration_and_take",[18,19,28,30,32,35]),
    ("racing_snapshot",[29]),("independent_centers_and_read_scope",[4]),
    ("no_spurious_wake",[23]),("million_incremental",[36])]:
    record(numbers,"scripts/t25.sh check · "+case,"tests.log",bool(re.search(r"::"+case+r" \.\.\. ok",tests)) and "test result: ok" in tests)
record([5],"scripts/t25.sh check","doc.log, api.log, edges.log",read("api.log").count("PASS ")==9 and "test result: ok" in read("doc.log") and "steal" in read("boundary.log"))
record([37],"scripts/t25.sh perf + latency","perf.csv, memory.csv, latency.csv",len(read("latency.csv").splitlines())==4 and len(read("perf.csv").splitlines())==340 and len(read("memory.csv").splitlines())==40)
record([38],"scripts/t25.sh perf","perf.log",read("perf.log").count("BLOCK,")==16)
record([39],"scripts/t25.sh pair","pair.csv, isolated.csv",
       len(read("pair.csv").splitlines())==68 and len(read("isolated.csv").splitlines())==12)
for n,mode in enumerate(["current","multi"],40):
    raw=read(mode+".log")
    samples=re.findall(r"seconds=([\d.]+).*threads=(\d+) fd=(\d+) live=(\d+)",raw)
    record([n],"scripts/t25.sh soak",mode+".log",samples and float(samples[-1][0])>=600 and samples[-1][3]=="0" and samples[-1][1:3]==samples[0][1:3] and raw.count("converged=true")==4 and "test result: ok. 1 passed" in raw)
results=read("history/results").splitlines()
for n,names in [(42,"verify capabilities public-release benchmarks"),(43,"selections"),(44,"linux interface route forwarding management check-forwarding check-management router topology runtime-current runtime-1 runtime-2 runtime-4 runtime-auto startup archive")]:
    ok = all("PASS "+name in results for name in names.split())
    if n == 42:
        ok = (ok and "Verification complete" in read("history/verify.log")
              and "test result: ok" in read("history/nodes.log")
              and "test result: ok" in read("history/faults.log")
              and len(read("t24/perf.csv").splitlines()) == 448
              and len(read("t23/perf.csv").splitlines()) == 704)
    elif n == 43:
        ok = ok and len(list((root/"history/trees").glob("*.tree"))) == 16
    elif n == 44:
        ok = (ok and "PASS M2" in read("history/topology.log")
              and "PASS T16 archive" in read("history/archive.log"))
    record([n],"scripts/t25.sh regression","history/results, rs-t25.json",ok)
native = all(len(read(arch+"/"+name+".csv").splitlines())==count
             for arch in ("arm64","x86_64")
             for name,count in [("perf",340),("memory",40),("pair",68),("latency",4),("isolated",12)])
record([45],"GitHub Actions Verify","rs-t25.json, arm64/, x86_64/",receipt("rs-t25") and native)
record([46],"scripts/t25.sh check + verify","boundary.log, example.log",all(r[2]=="PASS" for r in rows.values()) and "exit Err(Unavailable)" in read("example.log") and "exit Ok(())" in read("example.log") and all(Path("docs/reports/RS-T25-"+s+".md").is_file() for s in ["summary","design","subscription-report","performance-report","reliability-report","known-limitations"]))
names="""基线及快进 强类型 存储无关 实例与表绑定 访问边界 初始同步 新增 修改 删除 多键 跨表同版本 空事务 幂等 冲突 校验失败 Undo 故障 并发顺序 原子读取 热键 混合合并 独立消费 无关表 版本跳跃 有界去重 溢出 慢消费者 注册竞争 同步竞争 确认竞争 取消等待 释放 故障唤醒 实例隔离 跨表视图 百万增量 性能内存 同步尾延迟 交替基线 CurrentThread MultiThread 工作区回归 独立构建 组网及恢复 双架构 边界及交付""".split()
assert len(names)==len(rows)==46
print("# RS-T25 自动验收\n\n命令均从仓库根执行。证据相对 [本阶段目录](evidence/RS-T25/)，测试名用于定位。V46 仅检查交付前提，下一阶段须待正式裁决。\n")
print("|编号|项目|命令|结果|证据|\n|---|---|---|---|---|")
for i,name in enumerate(names,1):
    cmd,file,status=rows[i]
    print(f"|V{i}|{name}|`{cmd}`|{status}|{file}|")
sys.exit(any(r[2]!="PASS" for r in rows.values()))
