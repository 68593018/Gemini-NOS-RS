"""Build the acceptance matrix only from a real RS-T27 evidence directory."""
import csv
import json
from pathlib import Path
import re
import subprocess as sp
import sys

root=Path(sys.argv[1])
base="4bd5b0797968bd09ee82f116057e8ffe3bcb17b5"
results={}


def read(name):
    path=root/name
    return path.read_text() if path.is_file() else ""


def events(name,case):
    return [row for row in (json.loads(line[5:]) for line in read(name).splitlines()
            if line.startswith("DATA ")) if row.get("case")==case]


def receipt(name,branch):
    obj=json.loads(read(name+".json") or "{}")
    jobs=obj.get("jobs",[])
    sha=obj.get("commit","")
    if not sha or obj.get("branch")!=branch:
        return False
    if branch!="rs-t27":
        if sha!=base:
            return False
    else:
        if sp.call(["git","diff","--quiet",sha,"--","crates","products","Cargo.*","scripts","tools",".github"]):
            return False
        if not all({"M2 forwarding path and external ownership","RS-T27 production configuration and conversion"}
                   <={s["name"] for s in j["steps"]} for j in jobs):
            return False
    return (sorted(j["name"] for j in jobs)==["verify (ubuntu-24.04)","verify (ubuntu-24.04-arm)"]
            and all(j["conclusion"]=="success" and j["steps"] and
            all(s["conclusion"]=="success" for s in j["steps"]) for j in jobs))


def add(ids,cmd,files,ok):
    for i in ids:
        assert i not in results
        results[i]=(cmd,files,"PASS" if ok else "NOT VERIFIED")


def contains(name,*values):
    text=read(name)
    return all(v in text for v in values)


def test(name,*cases):
    return contains(name,"test result: ok.",*[case+" ... ok" for case in cases]) and "FAILED" not in read(name)


def source(name):
    return Path(name).read_text().split("#[cfg(test)]\nmod tests")[0]


def count(name):
    return len(read(name).splitlines())


def matrix(name,case):
    return sorted((e["n"],e["trial"],e["variant"]) for e in events(name,case))==sorted(
        (n,r,m) for n in (1000,10000) for r in range(4) for m in ("current","2"))


add([1],"git merge --ff-only + ls-remote","merge.log, refs, base.json",receipt("base","rs-t26")
    and contains("merge.log","Updating 6825b00..4bd5b07","Fast-forward")
    and all(base+"\trefs/heads/"+x in read("refs") for x in ("main","rs-t26"))
    and not sp.call(["git","merge-base","--is-ancestor",base,"HEAD"]))
add([2],"ci","main.json",receipt("main","main"))
sizes=[1000,10000,100000,1000000]
legacy=list(csv.reader(read("before/model.csv").splitlines()))
add([3],"baseline","before/ + baseline.log",len(legacy)==16 and
    {(int(row[0]),int(row[1])) for row in legacy}=={(n,r) for n in sizes for r in range(4)}
    and all(matrix("before/lab.log",x) for x in ("startup","delete","insert","interface","query4"))
    and contains("before/topology.log","PASS M2 current","PASS M2 2")
    and all(read("before/"+x) for x in ("host","lines","tree","resources")))
ports=source("crates/network/interface/src/lib.rs")
routes=source("crates/router/route/src/lib.rs")
router=source("products/router/src/product.rs")
mg=Path("crates/syscomp/management/src")
cli="\n".join(source(p) for p in mg.rglob("*.rs") if "bin" not in p.parts)
for i,domain,spec,code in [(4,"network/interface","InterfaceConfigTable",ports),(5,"router/route","StaticRouteConfigTable",routes)]:
    model=source("crates/model/"+domain+"/src/lib.rs")
    add([i],"check + product",domain+" + product.log",f"impl TableSpec for {spec}" in model and
        "register_persistent" in code and spec in code and "PASS independent" in read("product.log"))
add([6],"verify","Interface / Route register_config",all("BTreeMap::new()" in s and "register_persistent" in s for s in (ports,routes)))
add([7],"check","workspace",contains("workspace","nos-platform lib","nos-router bin"))
add([8],"verify","products/router/src/product.rs","Configuration::product" in router and
    not re.search(r'\.edit\(|\.with_entry\(|\.for_each\(|\.commit\(|\.register_persistent',router))
add([9],"check + verify","api.log, Management",read("api.log").count("PASS ")==9 and
    not re.search(r'\b(Storage|WriteHandle|Reader)\b',cli) and "c.commit(tx)" in cli)
old=not re.search(r'\b(Config<|Snapshot<|Transaction<|ProductConfig\b|previous: Mutex|Manager::projected)',cli+router+ports+routes+source("crates/platform/src/config/mod.rs"))
add([10,41],"verify","production sources",old and "ConfigSubscription" in ports and "ConfigSubscription" in routes)
p="product.log"
for ids,marker in [([11,12,13,15,18],"PASS independent sessions cross-table history"),
                   ([16,17,23],"PASS conflict atomicity candidate retry delete"),
                   ([30,31],"PASS multi-version rollback convergence unsaved"),
                   ([25],"PASS abort failed-apply interface delete"),
                   ([38,39],"PASS cold boot unsaved discarded empty history")]:
    add(ids,"check · product.py",p,contains(p,marker))
add([14],"check + perf","product.log, sessions.log",contains(p,"PASS abort") and contains("sessions.log","PASS concurrent save rollback disconnect"))
table="tables.log"
public="public.log"
add([19],"check","tables.log, public.log",test(table,"validation_retry_and_final_view","startup_rejection") and test(public,"actual_preimage_and_rule_recheck"))
add([20,21],"check + topology","product.log, m2-1.log",all(".resync(" in s for s in (ports,routes)) and contains(p,"PASS cold boot") and contains("m2-1.log","PASS M2 2"))
add([22,24],"check + soak","tables.log, soak-*.log",test(table,"merge_overflow_close","effective_only") and
    all(".next_with(" in s for s in (ports,routes)) and all(contains("soak-"+m+".log","PASS overflow failed-apply recovery") for m in ("current","2")))
add([26],"check + regression","public.log, history/route.log, history/interface.log",test(public,"closing_wakes_already_waiting_consumer") and
    all("SubscriptionUpdate::Closed" in s for s in (ports,routes)) and contains("history/route.log","PASS V34","PASS V35") and contains("history/interface.log","PASS V28"))
add([27,28],"check + perf","tables.log, model-1000.csv",test(table,"limits_and_gap") and
    all(f'limit("NOS_HISTORY_{key}", {value})' in router for key,value in [("RECORDS",128),("KEYS",10000)]) and
    all(read("model-1000.csv").count(f",history300,{n},")==4 for n in (0,4,128)))
add([29],"check","public.log",test(public,"latest_cancel_rollback_close_and_release"))
add([32],"check","shutdown.log",test("shutdown.log","shutdown_waits_for_disconnected_blocking_save"))
add([33],"check + perf","tables.log, sessions.log",test(table,"save_failures_and_order") and contains("sessions.log","PASS concurrent save rollback disconnect"))
add([34],"check","tables.log, product.log",test(table,"save_failures_and_order") and contains(p,"PASS save failure isolation"))
add([35,36,37],"check + regression","conversion.log, history/startup.log, history/archive.log",
    contains("conversion.log","PASS original preserved") and contains("history/startup.log","PASS identical version") and contains("history/archive.log","PASS T16 archive"))
add([40],"check + regression","tables.log, history/router.log",test(table,"startup_rejection") and contains("history/router.log","Corrupt","UnsupportedFormat","PASS Router functional"))
add([42],"check + verify","RS-T27-migration-report.md, public.log",Path("docs/reports/RS-T27-migration-report.md").is_file() and
    test(public,"successful_commit_precedes_business_and_public_state","concurrent_readers_only_see_complete_revisions"))
complexity=contains("complexity.log","rows=2000000 begin_get=0 candidate_get=1 scans=0","real_million_incremental ... ok")
add([43],"check","complexity.log, tables.log",complexity and "delta_capacity=0" in read(table))
def measured(ops):
    for n in sizes:
        values=list(csv.reader(read(f"model-{n}.csv").splitlines()))
        if not all(any(row[:4]==["TIME",str(n),str(r),op] and int(row[-1])>0 for row in values) for op in ops for r in range(4)):
            return False
    return True


add([44,45],"check + perf + pair","complexity.log, model-*.csv, paired.csv",complexity and measured(["commit","route_commit","consume","multi_rollback","single_rollback","resync_writer"]) and count("paired.csv")==32)
add([46],"perf + trace","model-*.csv, lab.log, trace.log",measured(["save","save_lock","startup","save_writer"]) and
    all(read(f"model-{n}.csv").count("MEM,after_load,")==4 for n in sizes) and
    all(matrix("lab.log",x) for x in ("startup","delete","insert","interface","query4")) and
    all(matrix("trace.log","trace_"+x) for x in ("delete","insert","interface")))
add([47],"perf","sessions.log",sorted((e["n"],e["trial"],len(e["samples"])) for e in events("sessions.log","sessions"))==
    [(n,r,n*20) for n in (1,4,8,16) for r in range(4)] and "PASS concurrent" in read("sessions.log"))
history=read("history/results").splitlines()


def passed(labels):
    return all("PASS "+label in history for label in labels.split())


add([48,49,50],"regression + topology","history/router.log, history/management.log, m2-1.log",passed("router management forwarding topology") and
    contains("m2-1.log","TCP verified","UDP verified","foreign retained","ping both True"))
add([51],"regression","history/runtime-*.log",passed("runtime-current runtime-1 runtime-2 runtime-4 runtime-auto"))
add([52],"topology","m2-1.log … m2-5.log","aarch64" in read("host") and all(contains(f"m2-{i}.log","PASS M2 current","PASS M2 2") and "Traceback" not in read(f"m2-{i}.log") for i in range(1,6)))
for i,mode in enumerate(("current","2"),53):
    file=f"soak-{mode}.log"
    finish=events(file,"finish")
    samples=events(file,"sample")
    add([i],"soak · "+mode,file,len(finish)==1 and finish[0]["elapsed"]>=1800 and finish[0]["live"]==0 and
        len(samples)>=59 and all(a["version"]<b["version"] for a,b in zip(samples,samples[1:])) and contains(file,"remaining_tasks=0","runtime_shutdown=complete","PASS overflow"))
add([55],"regression","history/nodes.log, faults.log, public-release.log",passed("capabilities public-release benchmarks") and
    all("test result: ok." in read("history/"+name+".log") for name in ("nodes","faults","public-release")) and
    not sp.call(["git","diff","--quiet",base,"--","crates/platform/src/data","crates/contract"]))
add([56],"check + legacy-soak + legacy-perf","tables.log, public.log, t23 … t26",test(table,"undo_and_retry","parked_faults","images_and_inverse","panic_during_registration") and
    all(re.search(r"test result: ok\. 1 passed.*finished in (?:6\d\d|[7-9]\d\d)\.",read(f"t{t}/{m}.log")) for t in range(23,27) for m in ("current","multi")) and
    all(count(name+".csv")==n for name,n in [("t23/perf",704),("t24/perf",448),("t25/perf",340),("t25/pair",68),("t25/latency",4),("t26/raw",1068),("t26/pair",192)]))
add([57],"regression","history/results, verify.log",passed("verify linux interface route forwarding management check-forwarding check-management router topology startup archive") and
    contains("history/verify.log","Verification complete","cargo fmt --all -- --check","cargo clippy --workspace",*[f"cargo test --workspace{f}{r} --locked" for f in (""," --all-features") for r in (""," --release")]))
add([58],"regression","history/selections.log, trees",passed("selections") and len(list((root/"history/trees").glob("*.tree")))==16)
add([59],"ci","final.json",receipt("final","rs-t27"))
reports="summary design migration-report startup-migration-report performance-report reliability-report known-limitations config-center-final-report".split()
add([60],"verify","reports, architecture, user-guide",all(Path(f"docs/reports/RS-T27-{s}.md").is_file() for s in reports) and
    all("RS-T27" in Path("docs/"+file+".md").read_text() for file in ("user-guide/config-center","architecture/config/config-center","architecture/software-architecture")) and
    not sp.call(["git","diff","--quiet",base,"--","Cargo.lock","crates/platform/Cargo.toml","crates/contract","crates/platform/src/data"]))
names="""已审核快进 main双架构 迁移前基线 接口表 静态路由表 业务选存储 Platform边界 产品装配 唯一写者 无双写 接口编辑 路由编辑 独立候选 取消与断线 不同键并发 同键冲突 保留重试 跨表提交 配置校验 接口初始同步 路由初始同步 增量消费 合并与删除 溢出恢复 失败恢复 关闭与重建 历史配置 淘汰边界 单版回滚 多版回滚 业务恢复 保存与退出 并发保存 故障隔离 旧格式转换 语义核对 原件保护 冷启动 未保存丢弃 损坏拒绝 旧机制清理 测试映射 百万Begin 单键提交 通知与回滚 持久化与资源 多会话 真实流量 业务与链路恢复 路由所有权 五种运行模式 五次M2 单线程长稳 多线程长稳 DataCore回归 配置回归 M0至M2 选配构建 双架构 专项交付""".split()
assert len(names)==len(results)==60
print("# RS-T27 自动验收矩阵\n")
print("命令列为 scripts/t27.sh 的子命令。原始记录见 [证据目录](evidence/RS-T27/)，解包方法见[交付摘要](RS-T27-summary.md)。版本回执与归档后分支最终 CI 分开核实。\n")
print("|编号|验收项|命令|结果|原始证据|\n|---|---|---|---|---|")
for i,label in enumerate(names,1):
    cmd,files,status=results[i]
    print(f"|V{i}|{label}|{cmd}|{status}|{files}|")
sys.exit(any(x[-1]!="PASS" for x in results.values()))
