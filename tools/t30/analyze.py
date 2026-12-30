"""Extract observed scan counts, startup episodes and selection timings."""
from collections import Counter, defaultdict
import csv
import json
import math
from pathlib import Path
import sys

root = Path(sys.argv[1])
out = Path(sys.argv[2])
out.mkdir(exist_ok=True)
with (out / "scans.csv").open("w") as f:
    w = csv.writer(f, lineterminator="\n")
    keys = "rib_scan rib_rows route_dump fib_scan fib_compared fib_ops fw_writes forward".split()
    w.writerow(["routes","case","width","remove",*("fib_batch_ops" if k=="fib_ops" else k for k in keys)])
    for n in (1000,10000):
        for suffix in ("","-batch"):
            for line in (root / "trace" / f"{n}{suffix}.log").read_text().splitlines():
                if not line.startswith("DATA "):
                    continue
                data = json.loads(line[5:])
                if data.get("case") not in {"add","delete","modify","down","up","batch","mixed"}:
                    continue
                counts = Counter()
                for k,v in data["events"]:
                    counts[k] += v
                w.writerow([n,data["case"],data.get("width",""),data.get("remove",""),*[counts[k] for k in keys]])
with (out / "cold.csv").open("w") as f:
    w = csv.writer(f,lineterminator="\n")
    w.writerow(["cycle","interface_recoveries","rib_batches","fw_rib_scans","route_dumps","fw_losses","fw_enobufs","ready_then_loss","fib_us","checked_us"])
    segment = []
    cycles = []
    for line in (root / "trace/cold.log").read_text().splitlines():
        segment.append(line)
        if not line.startswith("DATA "):
            continue
        row = json.loads(line[5:])
        if row.get("case") != "cold":
            continue
        cycles.append(row["cycle"])
        ready = "T28 fw_ready 1"
        first = segment.index(ready)
        losses = [i for i,s in enumerate(segment) if s.startswith("FW_LOSS ")]
        assert len(losses) == row["losses"]
        w.writerow([row["cycle"],row["recoveries"],len(row["batches"]),segment.count("T28 rib_scan 1"),segment.count("T28 route_dump 1"),len(losses),sum("ENOBUFS" in segment[i] for i in losses),int(any(i>first for i in losses)),row["fib_us"],row["checked_us"]])
        segment = []
    assert cycles == list(range(20))
with (out / "memory.csv").open("w") as f:
    w = csv.writer(f,lineterminator="\n")
    w.writerow(["routes","case","width","n","p50_ns","p95_ns","p99_ns","max_ns"])
    samples = defaultdict(dict)
    for line in (root / "memory.log").read_text().splitlines():
        if line.startswith("MEM,"):
            _,n,i,case,width,deleted,added,ns = line.split(",")
            samples[n,case,width][int(i)] = int(ns)
    assert len(samples) == 28
    for key,values in samples.items():
        assert sorted(values) == list(range(6))
        del values[0]
        v = sorted(values.values())
        w.writerow([*key,len(v),*(v[math.ceil(q*len(v))-1] for q in (.5,.95,.99,1))])
