"""Rebuild the RS-T28 evidence matrix. Missing evidence cannot imply success."""
from pathlib import Path
import json
import re
import subprocess as sp
import sys

root=Path(sys.argv[1])
reports=Path("docs/reports")
base="aa357ea622226428526f5c94fc42387854f57d43"
prev="4bd5b0797968bd09ee82f116057e8ffe3bcb17b5"
rows={}


def read(file):
    path=root/file
    return path.read_text() if path.is_file() else ""


def events(file,case):
    return [r for r in (json.loads(s[5:]) for s in read(file).splitlines() if s.startswith("DATA ")) if r.get("case")==case]


def has(file,*labels):
    s=read(file)
    return all(label in s for label in labels)


def unchanged(sha,*files):
    return sp.call(["git","diff","--quiet",sha,"--",*files])==0


def receipt(file,branch):
    r=json.loads(read(file+".json") or "{}")
    jobs=r.get("jobs",[])
    if r.get("branch")!=branch or sorted(j["name"] for j in jobs)!=["verify (ubuntu-24.04)","verify (ubuntu-24.04-arm)"]:
        return False
    required={"M2 forwarding path and external ownership","RS-T27 production configuration and conversion"}
    if branch=="rs-t28":
        required.add("RS-T28 RIB and FIB Patricia verification")
        if not unchanged(r["commit"],"crates","products","Cargo.toml","Cargo.lock",".github","tools/*.rs","tools/t28/*.rs"):
            return False
    elif r["commit"]!=base:
        return False
    return all(j["conclusion"]=="success" and required<={s["name"] for s in j["steps"]} and
               all(s["conclusion"]=="success" for s in j["steps"]) for j in jobs)


def add(ids,proof,ok):
    for i in ids:
        assert i not in rows
        rows[i]=(proof,"PASS" if ok else "NOT VERIFIED")


def tested(name):
    return has("prefix.log",name+" ... ok","test result: ok.") and "FAILED" not in read("prefix.log")


add([1],"refs、merge.log、after-refs、t27.json、main.json、A.host",receipt("t27","rs-t27") and receipt("main","main")
    and has("refs",prev+"\trefs/heads/main",base+"\trefs/heads/rs-t27") and has("after-refs",base+"\trefs/heads/main")
    and has("merge.log","Fast-forward") and has("A.host",base)
    and not sp.call(["git","merge-base","--is-ancestor",base,"HEAD"]))
closure=(reports/"RS-T27-closure.md").read_text()
add([2],"RS-T27-closure.md，正式审核编号与内容待逐条核对",all(f"CFG-L{i}" in closure for i in range(1,9))
    and "CLOSED WITH KNOWN LIMITATIONS" in closure and "逐号对应关系待核" not in closure and
    unchanged(base,"docs/reports/RS-T27-known-limitations.md","docs/reports/RS-T27-config-center-final-report.md"))
add([3],"t21-t22、patricia.log、迁移审计",unchanged("4887f818","crates/platform/src/data","crates/contract")
    and has("patricia.log","differential_v6 ... ok","differential_v4 ... ok","million_visits ... ok"))
add([4,5],"prefix.log · prefix_contract",tested("prefix_contract") and tested("batches_are_atomic_and_subtree_pages_are_bounded"))
for i,kind,name in [(6,"route","Rib"),(7,"forwarding","Fib")]:
    src=Path(f"crates/router/{kind}/src/lib.rs").read_text()
    add([i],kind+"/src/lib.rs、prefix.log",f"create_ordered_prefix::<{name}Table, _>(PatriciaTrie::default())" in src and tested("independent_business_tables"))
add([8],"prefix.log · independent_business_tables",tested("independent_business_tables"))
add([9,10],"before.txt、after.txt、product.rs",has("after.txt","route::create_rib()","forwarding::create_fib()") and
    not re.search("Patricia|RibTable|FibTable",Path("products/router/src/product.rs").read_text()))
history="config/history/"
def passed(*tasks):
    return all("PASS "+task in read(history+"results").splitlines() for task in tasks)
add([11,12],"config/history/compile.log、prefix.log",has(history+"compile.log","PASS writer-clone","PASS writer-move","PASS no-write","PASS no-elevation")
    and tested("independent_business_tables") and unchanged(base,"crates/platform/src/data"))
add([13,14,15,16,17,18],"prefix.log · check、public_and_static_handles",tested("public_and_static_handles") and tested("independent_business_tables"))
add([19,20],"prefix.log · independent_business_tables、batches_are_atomic_and_subtree_pages_are_bounded",
    tested("independent_business_tables") and tested("batches_are_atomic_and_subtree_pages_are_bounded"))
add([21],"patricia.log · million_visits",has("patricia.log","million_visits ... ok",*[f"W={w} {op} visits=" for w in (32,128) for op in ("head","mid","tail","lpm","desc")]))
add([22],"prefix.log、config/history/capabilities.log",tested("public_and_static_handles") and passed("capabilities"))
add([23,24,25,26],"prefix.log · hash_differential、独立订阅和原子页",all(tested(name) for name in
    ["independent_business_tables","hash_differential","batches_are_atomic_and_subtree_pages_are_bounded"]))
diff=sp.call(["python3","tools/t28/diff.py",str(root)],stdout=sp.DEVNULL,stderr=sp.DEVNULL)==0
ops=sp.call(["python3","tools/t28/compare_ops.py",str(root)],stdout=sp.DEVNULL,stderr=sp.DEVNULL)==0
add([27,28],"A.diff、B.diff、comparison.log、A.ops、B.ops、changes.log",diff and ops and tested("hash_differential"))
add([29,30],"comparison.log、config/history/route.log、forwarding.log",diff and passed("route","forwarding","check-forwarding") and
    unchanged(base,"crates/router/route/src/select.rs","crates/router/forwarding/src/kernel.rs"))
add([31,32],"comparison.log、config/history/topology.log",diff and has("comparison.log","Conflict","Kernel(","PASS recovered") and has(history+"topology.log","foreign retained"))
add([33,34],"config/history/topology.log",passed("topology") and has(history+"topology.log","PASS M2 current","PASS M2 2","TCP verified","UDP verified","ping both True"))
add([35,36],"comparison.log、carrier.log",diff and has("comparison.log","PASS add","PASS delete","PASS modify","PASS up","PASS down")
    and len(events("carrier.log","carrier"))==6)
add([37],"config/ 下 tables、public、shutdown、product、model-10000 和双架构回归",all(has("config/"+name+".log","test result: ok.") for name in ("tables","public","shutdown"))
    and has("config/model-10000.csv",",begin10000,",",commit,",",startup,") and has("config/product.log","PASS conflict","PASS save") and passed("verify"))
add([38],"config/product.log、conversion.log、history/startup.log",has("config/product.log","PASS multi-version","PASS cold boot","PASS save failure") and
    has("config/conversion.log","PASS original preserved") and passed("startup","archive"))
summary=read("summary.csv")
for i,proof,keys in [
    (39,"perf/[AB]-{rib,fib}、summary.csv",[f"{k},{n},batch_update,{v}," for k in ("rib","fib") for v in "AB" for n in (1000,10000,100000,1000000)]),
    (40,"perf/index-*、patricia.log",["lpm_hit","lpm_miss","ancestors","parent","descendants","nested"]),
    (41,"perf/index-*、patricia.log",[f"index_{k},1000000,page_tail_{w}," for k in ("rib","fib") for w in (64,256,1024)]),
    (42,"perf/*.log、分段 trace",[f"router,10000,{k},{v}," for k in ("start_fib_us","add_confirmed","modify_confirmed","down_confirmed","up_confirmed") for v in "AB"]),
    (43,"perf/*.log · cli",[f"cli,10000,{k}_4_uds_99,{v}," for k in ("rib_all","fib_all","rib_exact","fib_exact") for v in "AB"]),
    (44,"perf/concurrent-*、locks-*",["page_4_wait_p99","sub_4_read_guard","lpm_1_read_p99","lpm_4_writer_p99"])]:
    add([i],proof,all(k in summary for k in keys) and has("measure.log","PASS performance"))
add([45],"memory-*、network-*、stability.json",has("stability.json",'"current"','"2"') and
    all(has(f"memory-{mode}.log",f"PASS {mode} 600 live=0") and any(e["seconds"]>=600 and e["live"]==0 for e in events(f"network-{mode}.log","finish")) for mode in ("current","2")))
add([46],"network-* · restart",all([e["cycle"] for e in events(f"network-{m}.log","restart")]==list(range(1,51)) for m in ("current","2")))
add([47],"config/history/results、verify.log、faults.log、nodes.log",passed("verify","selections","capabilities","public-release","benchmarks","linux","interface","route","forwarding","management","check-forwarding","check-management","router","topology","startup","archive",*["runtime-"+m for m in ("current","1","2","4","auto")])
    and all(has(history+file+".log","test result: ok.") for file in ("nodes","faults")))
add([48],"workspace、A.tree、B.tree、config/history/trees、Cargo.lock",passed("selections") and len(list((root/history/"trees").glob("*.tree")))==16 and read("A.tree")==read("B.tree")!="" and unchanged(base,"Cargo.lock","Cargo.toml","crates/contract","crates/platform","crates/network","crates/syscomp") and
    not re.search(r"^\+.*\bunsafe\b",sp.check_output(["git","diff",base,"--","*.rs"],text=True),re.M))
final=json.loads(read("final.json") or "{}")
head=sp.check_output(["git","rev-parse","HEAD"],text=True).strip()
add([49],"code.json 验证迁移实现，final.json 须匹配交付 HEAD",receipt("code","rs-t28")
    and final.get("commit")==head and receipt("final","rs-t28"))
add([50],"docs/reports、evidence/RS-T28、总体架构",all((reports/f"RS-T28-{name}.md").is_file() for name in
    "summary rib-fib-migration prefix-query-report compatibility-report performance-report stability-report known-limitations".split())
    and "RS-T28" in Path("docs/architecture/software-architecture.md").read_text() and (reports/"evidence/RS-T28/baseline.tar.gz").is_file() and has("summary.csv","round4") and has("stability.json","cycles"))
names="""合并与基线 配置专项关闭与遗留编号 Patricia基线 PrefixKey 边界与规范化 RIB迁移 FIB迁移 实例独立 业务选择 Product边界 RIB唯一写者 FIB唯一写者 精确 LPM 父与祖先 后代 有序遍历 范围与定位 分页 游标删除 索引定位 公共Reader 批量原子与版本 同键合并 多订阅 溢出恢复 RIB差分 FIB差分 选路 内核语义 所有权 失败恢复 三路由器双主机 双向流量 静态路由变更 链路恢复 配置回归 启动保存回滚 Storage对照 前缀性能 百万分页 业务收敛 CLI并发 并发锁等待 双模式长稳 百次启停 历史回归 选配与依赖 双架构CI 工程交付""".split()
assert len(names)==len(rows)==50
print("# RS-T28 验收矩阵\n\n[证据解包及复算](RS-T28-summary.md)。CI 归档使用受测代码版本，交付提交另核对完整 SHA。\n")
print("|编号|项目|结果|证据或判据|\n|---|---|---|---|")
for i,name in enumerate(names,1):
    proof,status=rows[i]
    print(f"|V{i}|{name}|{status}|{proof}|")
sys.exit(any(status!="PASS" for _,status in rows.values()))
