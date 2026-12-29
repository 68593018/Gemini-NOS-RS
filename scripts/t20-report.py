"""Render medians and resource summaries from the raw ARM64 runs."""
from pathlib import Path
import json
import re
import sys

out = Path(sys.argv[1])


def table(labels, rows):
    print("|"+"|".join(labels)+"|")
    print("|"+"|".join(["---"]*len(labels))+"|")
    for row in rows:
        assert len(row) == len(labels)
        print("|"+"|".join(map(str, row))+"|")
    print()


def soak():
    ticks = int((out/"clk-tck").read_text())
    entries = []
    samples = []
    for mode in ["current", "multi"]:
        lines = (out/f"soak-{mode}.log").read_text().splitlines()
        assert lines[-2].startswith("runtime dropped")
        states = []
        found = set()
        for line in lines:
            r = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", line)}
            if line.startswith("ms="):
                states.append(r)
            if line.startswith("PASS tree="):
                name = "BTreeMap" if "tree=true" in line else "HashMap"
                assert r["ms"] >= 600000 and r["rows"] == 64
                assert r["version"] == r["mutations"] == 66*r["batches"]
                assert r["deliveries"] > 0 and r["resync"] > 0
                assert r["pages"] == (r["resync"] if name == "BTreeMap" else 0)
                entries.append([mode, name, *[r[k] for k in
                        ("ms", "batches", "version", "rows", "deliveries", "resync", "pages")]])
                found.add(name)
        assert found == {"HashMap", "BTreeMap"}
        assert len(states) >= 61 and states[-1]["tasks"] == 0
        cpu = (states[-1]["ticks"]-states[0]["ticks"])*100000/ticks/states[-1]["ms"]
        def span(key):
            values = [r[key] for r in states[1:-1]]
            return f"{min(values)}～{max(values)}"
        samples.append([mode, f"{cpu:.2f}%", span("rss"), span("pss"), span("threads"),
                        span("fd"), states[-1]["tasks"], lines[-2]])
    table(["模式","后端","毫秒","批次","成功变更及版本","行数","变化交付","重同步","分页"], entries)
    table(["模式","CPU","RSS KiB","PSS KiB","线程","FD","退出前 Task","Runtime 销毁后"], samples)


def load(name):
    return {tuple(row["case"]):row for row in
            map(json.loads, (out/(name+"-summary.jsonl")).read_text().splitlines())}


def performance():
    data = load("perf")
    assert len(data) == 385, len(data)
    scales = (1000, 10000, 100000, 1000000)
    print("## 基础操作\n")
    rows = []
    for mode in ("seq", "random"):
        for n in scales:
            for path in ("hash","tree"):
                def get(op):
                    return data[mode,n,path,op]
                b = get("build")
                rows.append([mode,n,path,round(b["total_ns"]/1e6,3),b["pss"]-b["base_pss"],
                             *[round(get(op)["ns"],2) for op in ("get","insert","update","remove")],
                             round(get("batch32")["total_ns"]/n,2),round(get("iterate")["ns"]/n,2)])
    table(["序列","规模","后端","建表 ms","PSS Δ KiB","查","插","改","删","批改/项","遍历/项"],rows)

    def pair(a,b):
        metric = "ns_each" if "ns_each" in a else "ns"
        x,y = a[metric],b[metric]
        return [round(x,2),round(y,2),round(y-x,2),f"{100*(y/x-1):+.1f}%",a["p99"],b["p99"]]

    labels = ["基准 ns","对照 ns","差值 ns","变化","基准 P99","对照 P99"]
    print("## BTreeMap 泛型与公共读取\n")
    rows = []
    for mode,n in [("read",i) for i in scales]+[("large",100000)]:
        for op,path in [("lookup","borrow"),("lookup","clone"),("resync","borrow")]:
            rows.append([mode,n,op,path,*pair(data[mode,n,"generic",op],data[mode,n,path,op])])
    table(["值","规模","操作","公共路径",*labels],rows)
    print("## 原生索引与公共有序访问\n")
    rows = []
    for key,r in data.items():
        mode,n,path,op = key
        if mode == "ordered" and path == "native" and (n == 1000000 or op.startswith("page-") and op.endswith("-64")):
            rows.append([n,op,*pair(r,data[mode,n,"public",op])])
    table(["规模","操作",*labels],rows)
    print("## 并发与写锁\n")
    rows = []
    for mode in ("current","multi"):
        for n in (1,4):
            for path in ["point","page64","page1024"]+(["sub"] if n==4 else []):
                def access(op):
                    return data[mode,n,path,op]
                rows.append([mode,n,path,round(access("write-batch")["ops_s"]),
                    access("consumer")["count"],access("consumer")["p50"],access("consumer")["p99"],
                    access("wait")["ns"],access("wait")["p99"],access("held")["p99"]])
    table(["模式","消费者数","操作","批/s","消费样本","P50","P99","等锁均值","等锁 P99","持锁 P99"],rows)
    print("## HashMap 历史回归\n")
    data = load("historical")
    assert len(data)==24
    rows = []
    for k,r in data.items():
        if k[-2]=="A":
            rows.append([" ".join(map(str, (*k[:-2],k[-1]))),*pair(r,data[(*k[:-2],"B",k[-1])])])
    table(["场景",*labels],rows)


if sys.argv[2]=="soak":
    soak()
else:
    performance()
