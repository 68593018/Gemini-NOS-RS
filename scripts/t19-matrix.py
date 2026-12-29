"""Validate evidence before emitting the RS-T19 functional verification matrix."""
from pathlib import Path
import json
import re
import sys

root = Path(sys.argv[1])


def read(file):
    return (root/file).read_text()


def check(file, *markers):
    for text in markers:
        assert text in read(file), (file, text)


def jobs(file, branch, sha):
    rows = json.loads(read(file))["jobs"]
    assert {j["name"] for j in rows} == {"verify (ubuntu-24.04-arm)", "verify (ubuntu-24.04)"}
    assert all(j["conclusion"] == "success" and j["head_branch"] == branch and
               j["head_sha"] == sha for j in rows)
    return rows[0]["run_id"]


base = "5b8bb7f74e5229e4d8202c670c6c89ee869c13f3"
assert jobs("t18.json", "rs-t18", base) == 52551619042
assert jobs("main.json", "main", base) == 52625233333
build = jobs("code-ci.json", "rs-t19", "316482e81a780845a965445c2746013b189865b2")
check("baseline.log", "b1b9607..5b8bb7f", "e653d896997b6a36e86ce02c6fb2d4f67d3c6877")
check("audit.log", "PASS M1")
assert len(list((root/"trees").glob("*.tree"))) == 16
assert read("selections.log").count("PASS ") == 16
for name in ("verify selections capabilities public-release benchmarks linux interface route "
             "forwarding management check-forwarding check-management router topology "
             "runtime-current runtime-1 runtime-2 runtime-4 runtime-auto startup archive").split():
    assert "PASS "+name in read("results").splitlines(), name
check("verify.log", "Verification complete", "PASS python3 scripts/check-linux.py",
      "114 passed", "erased_subscribers_recover_after_single_and_mid_batch_wrap ... ok")
check("compile.log", *("PASS "+name for name in
      "control writer-clone writer-move no-write no-elevation wrong-spec frozen consumed basic-only not-prefix no-clone escape await hash-unordered".split()))
check("public-test.log", "iterations=1000", "7 passed")
check("public-release.log", "7 passed", "erased_subscribers_recover_after_single_and_mid_batch_wrap ... ok")
check("capabilities.log", "4 passed")
check("archive.log", "PASS T16")
check("startup.log", "PASS identical")
for mode in ("current", "multi"):
    name = "soak-"+mode+".log"
    check(name, "PASS 100 directories")
    rows = re.findall(r"PASS id=(\d+) elapsed_ms=(\d+) epoch=(\d+) version=(\d+)", read(name))
    assert sorted(i for i, *_ in rows) == ["1", "2"]
    assert all(int(ms) >= 600000 and int(e)*16 == int(v) for _,ms,e,v in rows)
    assert re.findall(r"tasks=(\d+)", read(name))[-1] == "0"
assert read("alloc.log").count("windows=2 allocations=0 positive=100") == 3
assert len(read("summary.jsonl").splitlines()) == 36
assert len(read("directory.jsonl").splitlines()) == 24
assert len(read("phases.csv").splitlines()) == 97
items = """基线快进与双架构 main|baseline.log main.json t18.json
Contract 与 Platform 边界|trees audit.log
Basic 原接口|audit.log verify.log
Ordered 接口|capabilities.log
Prefix 接口|capabilities.log
32 与 128 位规范键|capabilities.log
独立及双能力|capabilities.log
无能力拒绝|compile.log capabilities.log
公共表创建|public-test.log
同规格重复注册|public-test.log
同名异型|public-test.log
缺表|public-test.log
准备阶段能力检查|capabilities.log
多实例隔离|public-test.log soak-multi.log
跨实例请求|public-test.log
冻结|compile.log
获取及缓存|public-test.log
无目录查询路径|public-test.log reader.rs
唯一 Writer|compile.log public-test.log
只读权限|compile.log
私有表隔离|public-test.log
不可克隆值|public-test.log compile.log
引用不能逃逸|compile.log
借用不能跨 await|compile.log
Basic 类型擦除|public-test.log capabilities.log
Ordered 类型擦除|capabilities.log
Prefix 类型擦除|capabilities.log
范围与后继|capabilities.log
删游标分页|capabilities.log
初始同步|public-test.log
单写版本|public-test.log
批量可见性|public-release.log soak-multi.log
同键合并|public-test.log
独立通知|public-test.log
溢出恢复|public-test.log soak-current.log
单次及批中回绕|public-release.log
等待取消|public-test.log
写端退出|public-test.log
句柄寿命|public-test.log
无逐次等待装箱|alloc.log subscription.rs
多线程读写|public-release.log soak-multi.log
原泛型接口|audit.log verify.log
M1 完整回归|verify.log
M0～M2 及启动兼容|verify.log results startup.log archive.log
三路由器两主机|topology.log
性能实测|summary.jsonl directory.jsonl
持续稳定性|soak-current.log soak-multi.log
ARM64 CI|code-ci.json
x86_64 CI|code-ci.json
报告及证据|RS-T19-*.md"""
assert len(items.splitlines()) == 50
for suffix in "summary storage-interface public-table-directory reader-subscription compatibility-report performance-report verification".split():
    assert Path(f"docs/reports/RS-T19-{suffix}.md").stat().st_size > 100
print("|编号|验证内容|结果|证据|\n|---|---|---|---|")
for i, line in enumerate(items.splitlines(), 1):
    title, files = line.split("|")
    status = "CONDITIONAL" if i == 46 else "PASS"
    print(f"|V{i}|{title}|{status}|{files}|")
