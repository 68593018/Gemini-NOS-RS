"""Summarize measured trials from the raw logs. Quantiles use nearest ranks."""
from collections import defaultdict
import csv
import gzip
import json
import math
from pathlib import Path
import sys


def records(root):
    for path in sorted(root.glob("PERF-*/*.log*")):
        with (gzip.open if path.suffix==".gz" else open)(path,"rt") as f:
            for line in f:
                if line.startswith("DATA "):
                    yield path.name.split(".")[0],json.loads(line[5:])


def summarize(root):
    groups=defaultdict(list)
    failed=[]
    for suite,row in records(root):
        if row["case"]=="failure":
            failed.append(row)
        if row.get("trial")==0:
            continue
        keys="case variant n d batch sub op k delta top mode".split()
        index=(suite,*(row.get(key,"") for key in keys))
        for key,value in row.items():
            if key not in keys+["trial","at"] and type(value) in (float,int):
                groups[index+(key,)].append(value)
        for sample in row.get("samples",[]) if isinstance(row.get("samples"),list) else []:
            for key,value in zip(["e2e_ns","business_ns","nonquery_ns","residual_ns","bytes"],sample):
                groups[index+(key,)].append(value)
        for key in ["rtt","values","starts"]:
            if key=="values" and row["case"]!="instances":
                continue
            for sample in row.get(key,[]):
                if type(sample) is dict:
                    for metric,value in sample.items():
                        groups[index+("node_"+metric,)].append(value)
                else:
                    groups[index+(key+"_ms",)].append(sample)
    with (root/"summary.csv").open("w") as f:
        writer=csv.writer(f,lineterminator="\n")
        writer.writerow(["suite","case","variant","n","d","batch","sub","op","k","delta","top","mode",
                         "metric","count","min","p50","p95","p99","p999","max"])
        for index,values in groups.items():
            values.sort()
            writer.writerow([*index,len(values),min(values),
                             *(values[math.ceil(q*len(values))-1] for q in [.5,.95,.99,.999]),max(values)])
    print(len(groups),"series",len(failed),"failed shutdown assertions")
    return failed


def compare(root,history):
    def rows(p):
        with p.open() as f:
            return {tuple(r[:13]):float(r[15]) for r in list(csv.reader(f))[1:]}
    current=rows(root/"summary.csv")
    old=rows(history/"summary.csv")
    with (root/"comparison.csv").open("w") as f:
        writer=csv.writer(f,lineterminator="\n")
        writer.writerow(["series","old_p50","new_p50","ratio"])
        for key in sorted(current.keys()&old.keys()):
            writer.writerow(["/".join(key),old[key],current[key],current[key]/old[key] if old[key] else ""])


if __name__=="__main__":
    path=Path(sys.argv[1])
    failed=summarize(path)
    if len(sys.argv)>2 and sys.argv[2]:
        compare(path,Path(sys.argv[2]))
    sys.exit(bool(failed))
