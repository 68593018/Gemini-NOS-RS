"""Alternate matching RS-T6 binaries. Pass baseline and candidate target directories."""
import csv
import json
from pathlib import Path
from statistics import median
import subprocess
import sys

root = Path(__file__).parent
cases = [
    ("metrics", "P5-read", 64, 0, ["write","read"]),
    ("profile", "P5-lock", 64, 0, ["write","read"]),
    ("metrics", "P2-B", 64, 16, ["write","consume"]),
    ("metrics", "P6-config", 1, 8, ["begin","commit","receive"]),
    ("metrics", "P1-batch", 64, 0, ["update"]),
    ("standard", "P9", 256, 4, ["write"]),
]
with (root/"alternating.csv").open("w") as log:
    w = csv.writer(log,lineterminator="\n")
    w.writerow("variant case batch subs trial side op rate_s elapsed_ns samples p999 wait_ns held_ns".split())
    for variant,case,batch,subs,ops in cases:
        dist = {op:[[],[]] for op in ops}
        for trial in range(13):
            for i in [trial % 2, 1-trial % 2]:
                binary = Path(sys.argv[i+1])/variant
                output = subprocess.check_output([binary,case,"100000",str(batch),str(subs)], text=True,timeout=120)
                rows = [json.loads(line) for line in output.splitlines()]
                if variant == "standard":
                    r=rows[0]
                    r.update(op="write",rate_s=r["writes_s"],elapsed_ns=r["write_ns"])
                for op in ops:
                    r=next(x for x in rows if x["op"]==op)
                    w.writerow([variant,case,batch,subs,trial,["before","after"][i],op]+
                               [r.get(k,"") for k in ("rate_s","elapsed_ns","samples","p999","wait_ns","held_ns")])
                    if trial:
                        dist[op][i].append(r["rate_s"])
        for op,(a,b) in dist.items():
            assert len(a)==len(b)==12
            print(case,op,"before",min(a),median(a),max(a),"after",min(b),median(b),max(b),
                  "ratio",median(b)/median(a),"wins",sum(x<y for x,y in zip(a,b)),flush=True)
