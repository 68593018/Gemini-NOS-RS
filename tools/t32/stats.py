"""Nearest ranks, one warm-up excluded. Show paired median degradation counts."""
from collections import defaultdict
from pathlib import Path
from statistics import median
import json, math, sys, csv

data=defaultdict(dict)
for name in ("perf","trace","links"):
    for line in (Path(sys.argv[1])/name).read_text().splitlines():
        if not line.startswith("DATA "):
            continue
        r=json.loads(line[5:])
        if not r.get("trial"):
            continue
        key=r["kind"],r["n"]
        side=r["tag"][0],r["trial"]
        labels=("parse","validate","dispatch") if key[0]=="stages" else ("query","execute","uds")
        for label,values in zip(labels,zip(*r["samples"])):
            data[key+(label,)][side]=values
        if key[0]!="stages":
            for label in ("rate","cpu","rss","pss"):
                data[key+(label,)][side]=[r[label]]
assert len(data)==55
def stats(rows):
    v=sorted(rows)
    return [len(v)]+[round(v[math.ceil(len(v)*p)-1],3) for p in (.5,.95,.99,1)]
w=csv.writer(sys.stdout,lineterminator="\n")
w.writerow(["case","routes","metric"]+[s+k for s in "AB" for k in ("_n","_p50","_p95","_p99","_max")]+["delta_pct","worse10_rounds"])
for key,groups in sorted(data.items()):
    a,b=[stats([v for i in range(1,6) for v in groups[s,i]]) for s in "AB"]
    direction=-1 if key[-1]=="rate" else 1
    worse=sum(direction*(median(groups["B",i])/median(groups["A",i])-1)>.1 for i in range(1,6))
    w.writerow([*key,*a,*b,round(100*(b[1]/a[1]-1),2),worse])
