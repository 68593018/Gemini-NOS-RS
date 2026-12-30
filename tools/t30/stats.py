"""Nearest-rank quantiles of T29 two-worker production samples."""
import csv
import json
import math
from pathlib import Path
import sys

root = Path(sys.argv[1])
writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["routes","case","metric","n","p50","p95","p99","max"])
for n in (1000,10000):
    runs = []
    for i in range(6):
        lines = (root / f"{n}-{i}.log").read_text().splitlines()
        assert lines[-1].startswith("removed namespaces")
        rows = [json.loads(s[5:]) for s in lines if s.startswith("DATA ")]
        assert any(r.get("case") == "stop" for r in rows)
        for r in rows:
            if "case" in r:
                assert (r["n"],r["trial"],r["tag"]) == (n,i,"T29")
        if i:
            runs.extend(rows)
    for op in ("delete","add","modify","down","up","start"):
        metrics = ["fib_us"] if op == "start" else ["rib","fib","confirmed"]
        for key in metrics + ["Rss","Pss","cpu_s"]:
            values = sorted(r[key] for r in runs if r.get("case") == op)
            assert len(values) == 5
            writer.writerow([n,op,key,len(values),*(values[math.ceil(len(values)*q)-1] for q in (.5,.95,.99,1))])
