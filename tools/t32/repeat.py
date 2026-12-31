"""Recheck 10K single-session variance with longer steady-state runs."""
from pathlib import Path
import statistics
import sys
import json
import math

if len(sys.argv)==1:
    import perf
    standard=perf.batch
    def single(lab,tag,n,trial,kind,cmds,reps):
        if kind=="single":
            standard(lab,tag,n,trial,"warm",cmds,256)
            standard(lab,tag,n,trial,kind,cmds,4096)
    perf.batch=single
    perf.run(10000,False,False)
else:
    rows={}
    for line in Path(sys.argv[1]).read_text().splitlines():
        if not line.startswith("DATA "):
            continue
        row=json.loads(line[5:])
        if row.get("kind")=="single" and row["trial"]:
            rows[row["tag"],row["trial"]]=row["samples"]
    assert len(rows)==10
    print("metric side n P50 P95 P99 max pair_medians")
    for i,metric in enumerate(("query","execute","uds")):
        for tag in "AB":
            samples=[[s[i] for s in rows[tag,j]] for j in range(1,6)]
            v=sorted(sum(samples,[]))
            print(metric,tag,len(v),*(v[math.ceil(len(v)*p)-1] for p in (.5,.95,.99,1)),
                  [statistics.median(r) for r in samples])
