"""Verify the archived measurements. An optional GitHub jobs response closes V40."""
import hashlib
import json
from pathlib import Path
import subprocess as sp
import sys

root = Path(sys.argv[1])
sp.run([sys.executable, "scripts/t20-audit.py", root], check=True, stdout=sp.DEVNULL)
for mode, file in [("soak","stability"), ("perf","performance")]:
    rendered = sp.check_output([sys.executable, "scripts/t20-report.py", root, mode])
    assert rendered == (root/(file+".md")).read_bytes()


def check(file, *markers):
    data = (root/file).read_text()
    for marker in markers:
        assert marker in data, (file, marker)


check("compile.log", "PASS tree-owner", "PASS tree-no-clone", "PASS hash-unordered")
for file in ["targeted.log", "btree-release.log"]:
    check(file, "8 passed", "btree_single_and_mid_batch_wrap ... ok", "rounds=2000 version=6970",
          "start=999936 comparisons=", "pages_are_live_and_bounded ... ok")
for label in ("verify selections capabilities public-release benchmarks linux interface route "
              "forwarding management check-forwarding check-management router topology "
              "runtime-current runtime-1 runtime-2 runtime-4 runtime-auto startup archive").split():
    assert "PASS "+label in (root/"results").read_text().splitlines()
check("topology.log", "ping both True", "TCP verified", "UDP verified", "foreign retained", "PASS M2")
check("archive.log", "PASS T16")
check("startup.log", "PASS identical")
assert (root/"startup-t18.bin").read_bytes()==Path("docs/reports/evidence/RS-T18/startup.bin").read_bytes()
for row in (root/"soak.sha256").read_text().splitlines():
    sha, file = row.split()
    if file.startswith("crates/"):
        assert hashlib.sha256(Path(file).read_bytes()).hexdigest()==sha

items = """快进及基线核实|baseline.log t19.json main.json
BTreeMap 正式实现|audit.log storage.rs
基础增删改查|targeted.log
替换及删除返回值|targeted.log
非 Clone 借用|targeted.log
Range 边界|btree-release.log
Seek|btree-release.log
Next|btree-release.log
删除游标后继续|btree-release.log
空表及异常区间|targeted.log
泛型读写复用|targeted.log
公共 Reader|targeted.log
OrderedReader|targeted.log
不支持能力拒绝|targeted.log compile.log
唯一 Writer|compile.log
两种后端共存|targeted.log stability.md
同规格跨实例隔离|targeted.log
有界分页|btree-release.log
实时弱一致性|btree-release.log
索引定位和借用|storage.rs btree-release.log performance.md
初始重同步|targeted.log
批量及同键合并|btree-release.log
独立订阅|targeted.log
溢出及回绕|btree-release.log
重同步、取消和退出|targeted.log
后端差分|targeted.log
单线程并发|soak-current.log perf.jsonl
多线程并发|soak-multi.log perf.jsonl
基础性能|performance.md
百万项有序查询|performance.md perf.jsonl
公共 Reader 开销|performance.md
HashMap 历史回归|historical.jsonl compare.sha256
CurrentThread 600 秒|soak-current.log
MultiThread 600 秒|soak-multi.log
原有 114 项回归|audit.log verify.log
16 组独立构建与裁剪|selections.log trees
三路由器两主机|topology.log
启动文件及五种 Runtime|archive.log startup.log runtime-*.log
架构边界、依赖及 unsafe|audit.log metadata.json"""
assert len(items.splitlines())==39
print("|编号|内容|状态|证据|\n|---|---|---|---|")
for i, line in enumerate(items.splitlines(),1):
    name,proof=line.split("|")
    print(f"|V{i}|{name}|PASS|{proof}|")
if len(sys.argv)==3:
    jobs=json.loads(Path(sys.argv[2]).read_text())["jobs"]
    sha=sp.check_output(["git","rev-parse","HEAD"],text=True).strip()
    assert len(jobs)==2 and {j["name"] for j in jobs}=={"verify (ubuntu-24.04-arm)","verify (ubuntu-24.04)"}
    assert all(j["head_sha"]==sha and j["head_branch"]=="rs-t20" and j["conclusion"]=="success"
               and j["run_id"]==jobs[0]["run_id"] for j in jobs)
    print(f'|V40|最终提交双架构 CI|PASS|Run {jobs[0]["run_id"]}|')
else:
    print("|V40|最终提交双架构 CI|NOT VERIFIED|归档时尚未推送，最终状态见提交后回执|")
