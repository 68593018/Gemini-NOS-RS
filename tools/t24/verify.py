"""Generate RS-T24 acceptance and stability tables from the archived observations."""
import csv
import json
from pathlib import Path
import re
import subprocess as sp

reports = Path("docs/reports")
root = reports / "evidence/RS-T24"
base = "fdab5ba65a8a6df0e284e9c7ec322ed7a561ccb9"


def text(name):
    return (root/name).read_text()


def git(*args):
    return sp.check_output(["git", *args], text=True).strip()


def receipt(name, branch, sha):
    data = json.loads(text(name+".json"))
    assert data["branch"] == branch and data["commit"] == sha
    jobs = data["jobs"]
    assert sorted(j["name"] for j in jobs) == ["verify (ubuntu-24.04)", "verify (ubuntu-24.04-arm)"]
    for j in jobs:
        assert j["conclusion"] == "success"
        if branch == "rs-t24":
            steps = {s["name"] for s in j["steps"] if s["conclusion"] == "success"}
            assert {"RS-T24 transaction probes","RS-T23 configuration probes",
                    "Run ./scripts/verify.sh","M2 forwarding path and external ownership",
                    "Product runtime modes","Management CLI namespace integration",
                    "Run python3 scripts/t18-build.py target/verification/selections"} <= steps
    return data["url"]


def soak(mode):
    raw = text(mode+".log")
    assert "test result: ok. 1 passed" in raw and "panicked" not in raw
    rows = [dict((k,int(v)) for k,v in re.findall(r"(\w+)=(\d+)",line))
            for line in raw.splitlines() if line.startswith("mode="+mode)]
    assert [r["editors"] for r in rows] == [1,4,16,32]
    previous = reads = 0
    for row in rows:
        count = row["changed_tx"]
        assert count > previous and row["reader_checks"] > reads
        assert row["attempts"] == row["candidates"] == count*4
        assert row["version"] == row["conflicts"] == row["idempotent"] == row["rejected"] == count
        assert row["keys"] == count*3
        previous, reads = count,row["reader_checks"]
    samples = [[float(t),*map(int,nums)] for t,*nums in re.findall(
        r"seconds=([\d.]+) Rss:\s+(\d+) kB Pss:\s+(\d+) kB user_ticks=(\d+) sys_ticks=(\d+) threads=(\d+) fd=(\d+) live=(\d+)",raw)]
    assert len(samples)>=40
    end = samples[-1]
    assert end[0]>=600 and end[-1]==0 and end[5:7]==samples[0][5:7]
    assert {3,6,18,34} <= {s[-1] for s in samples}
    def span(i):
        vals=[s[i] for s in samples[1:]]
        return f"{min(vals)}–{max(vals)}"
    cpu=100*(end[3]+end[4])/int(text("clk-tck"))/end[0]
    values=[row[key] for key in ["candidates","attempts","changed_tx","keys","conflicts","idempotent","rejected","version","reader_checks"]]
    return ("|"+mode+"|"+"|".join(map(str,values))+"|",
            f"|{mode}|{end[0]}|{cpu:.1f}%|{span(1)}|{span(2)}|{span(5)}|{span(6)}|{end[-1]}|")


def reliability():
    rows=[soak(m) for m in ["current","multi"]]
    (reports/"RS-T24-reliability-report.md").write_text(f"""# RS-T24 可靠性报告

两个 Release 测试进程在 ARM64 双核同时运行，各约 600 秒，未与性能测量重叠。
每种 Runtime 各分四阶段，编辑者数依次为 1、4、16、32，另有两个持续读取任务。
每个编辑者负责独立键，先创建三个 Candidate 并在提交前定期让出执行权，
分别验证三表成功、相同目标幂等、过期原值冲突，再提交违反约束的事务。
每轮断言各结果类别，表中计数按已完成的完整轮数换算。成功列只计实际变化，幂等成功另列。
Reader 检查数仅含两个读任务，另有编辑者自身和隔离实例检查。
各阶段复核全部键、三表一致性、版本和每键代次增量之和，独立中心保持版本零。

|Runtime|创建|尝试|成功|写键|冲突|幂等|校验失败|版本|Reader 检查|
|---|---|---|---|---|---|---|---|---|---|
{rows[0][0]}
{rows[1][0]}

|Runtime|秒|CPU|RSS KiB|PSS KiB|线程|FD|最终存活任务|
|---|---|---|---|---|---|---|---|
{rows[0][1]}
{rows[1][1]}

资源按约 15 秒及阶段末采样，范围排除启动瞬间，CPU 按单核 100% 计算。
记录来自 [current.log](evidence/RS-T24/current.log) 和 [multi.log](evidence/RS-T24/multi.log)。
稳定性测试没有启用故障注入。故障测试单独运行，详见[事务报告](RS-T24-transaction-report.md)。
""")


def performance():
    raw = list(csv.reader(text("perf.csv").splitlines()))
    assert len(raw)==448 and len({tuple(row[1:5]) for row in raw})==448
    assert len(text("pair.csv").splitlines())==5632 and len(text("baseline.csv").splitlines())==704
    for tag,r,n,k,op,count,p50,p95,p99,maximum,rate,wait,hold,writes,undo,mem in raw:
        assert tag=="TX" and int(r) in range(4) and int(n) in [1000,10000,100000,1000000]
        assert 0<int(p50)<=int(p95)<=int(p99)<=int(maximum) and float(rate)>0
        expected={"multi":3*int(k),"hash":int(k),"tree":int(k),"undo":int(k),
                  "add":1,"delete":1,"full":1,"parallel":3}.get(op,0)
        assert int(writes)==expected and int(undo)==(int(k) if op=="undo" else 0)
        if op=="undo":
            assert 0<int(mem)<=200*int(k)
    for k in [1,10,100,1000]:
        costs={row[-1] for row in raw if row[4]=="undo" and int(row[3])==k}
        assert len(costs)==1
    assert len(text("summary.csv").splitlines())==113


def verify():
    code=json.loads(text("code.json"))["commit"]
    t23=receipt("t23","rs-t23",base)
    main=receipt("main","main",base)
    ci=receipt("code","rs-t24",code)
    assert "Fast-forward" in text("ff.txt") and base in text("base.txt")
    for old,new in [("4887f81",base),(base,code),(code,"HEAD")]:
        git("merge-base","--is-ancestor",old,new)
    paths=["crates","products","Cargo.toml","Cargo.lock"]
    assert not git("diff",code,"--",*paths,".github","tools/t24/perf.rs","tools/t24/soak.rs")
    files=git("diff","--name-only",base,"--",*paths).splitlines()
    assert len(files)==5 and all(p.startswith("crates/platform/src/config/tables") for p in files)
    src=Path("crates/platform/src/config/tables/transaction.rs").read_text()
    assert "RS-T25" in src and "state.version = version" in src and "pub fn subscribe" not in src
    assert "nos-platform lib" in text("edges.log") and "Finished" in text("clippy.log")
    assert "PASS M2 current" in text("topology.log") and "PASS M2 2" in text("topology.log")
    assert "PASS T16 archive" in text("startup.log")
    tests=text("tests.log")
    assert "17 passed; 0 failed" in tests and "with_running" in text("doc.log")
    assert tests.count("undo=(2, 2, 0) commit=(2, 1, 0)")==4
    assert tests.count("get,iter,clone=(2, 0, 1)")==4
    performance()
    reliability()
    for name in ["summary","design","performance-report","transaction-report","reliability-report","known-limitations"]:
        assert (reports/f"RS-T24-{name}.md").stat().st_size>300
    groups=[
        ("ff.txt / main.json / t23.json","基线与快进"),
        ("barrier_atomic_reads","事务边界 缓存表保护 Candidate取值 读一致性"),
        ("lock_order_and_reentry","锁顺序及重入"),
        ("mutations_conflict_idempotence_aba","新增 修改 删除"),
        ("undo_and_retry","多键提交"),
        ("validation_retry_and_final_view","跨表提交"),
        ("parallel_writers","不同键并发 同键冲突"),
        ("mutations_conflict_idempotence_aba","新增及删除冲突 相同目标 空事务与无变化"),
        ("exact_idempotent_view_and_preimage","部分幂等"),
        ("mutations_conflict_idempotence_aba","ABA 跨实例拒绝"),
        ("validation_retry_and_final_view","模型复验 单表业务约束 跨表约束 最终视图 校验拒绝"),
        ("barrier_atomic_reads","跨表原子可见"),
        ("mutations_conflict_idempotence_aba","统一版本与溢出"),
        ("undo_and_retry","失败不推进版本 Undo恢复"),
        ("barrier_atomic_reads","跨表部分写入恢复"),
        ("undo_failure_and_poison","Undo失败"),
        ("storage_panic_and_poison","存储异常与中毒"),
        ("read_panic_fails_closed","缓存故障感知"),
        ("undo_failure_and_poison","独立实例和运行表"),
        ("perf.csv / summary.csv","百万表单键 多键多表"),
        ("bounded_transaction","无全表复制和扫描"),
        ("perf.csv / summary.csv","Undo增量空间"),
        ("pair.csv / perf.csv","双层锁与编辑回归"),
        ("parallel_writers","多Candidate并发"),
        ("independent_centers_and_read_scope","Reader与Commit"),
        ("current.log","CurrentThread600秒"),
        ("multi.log","MultiThread600秒"),
        ("code.json","历史工作区与DataCore"),
        ("topology.log / startup.log","真实组网与Startup"),
        ("edges.log / code.json","依赖与裁剪"),
        ("code.json","双架构CI"),
        ("transaction.rs / design.md","通知衔接"),
        ("verify.py / 文件差异","架构及证据"),
    ]
    rows=[]
    for evidence,names in groups:
        if "_" in evidence and "/" not in evidence:
            assert f"::{evidence} ... ok" in tests
        for name in names.split():
            rows.append(f"|V{len(rows)+1}|{name}|PASS|{evidence}|")
    assert len(rows)==48
    print(f"""# RS-T24 自动化验收

[基线 CI]({t23})、[main CI]({main}) 和 [生产代码双架构 CI]({ci}) 已按提交、分支和作业核对。
代码版本为 `{code}`，归档提交的独立 CI 在最终交付消息中给出。
[证据目录](evidence/RS-T24/) 的 tests.log 包含预期且已捕获的故障注入 Panic。
V47、V48 自动检查源码边界和文件清单，设计语义另经人工可复核的源码分析。

|编号|项目|结果|测试或证据|
|---|---|---|---|""")
    print("\n".join(rows))
    print("""
## 复现

使用 scripts/t24.sh 加 check、regression、pair、perf、soak 子命令，第二参数为证据目录。
regression 先运行 cargo build --locked --release --workspace --all-features。
pair 需包含基线历史，perf 和 soak 分开运行。CI 证据由 tools/t23/ci.py RUN BRANCH SHA 获取。
python3 tools/t24/perf.py docs/reports/evidence/RS-T24 生成性能报告及 summary.csv。
python3 tools/t24/verify.py 复核归档、生成可靠性报告并输出本表。""")


verify()
