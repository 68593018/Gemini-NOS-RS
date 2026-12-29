"""Repeat noisy concurrent cases with 12 mirrored trials and the same binaries."""
from pathlib import Path
from statistics import median
import json
import sys

sys.dont_write_bytecode=True
from t19_perf import measure

out=Path(sys.argv[1])
if len(sys.argv)==3:
    cases=[(str(Path(sys.argv[2])/"t19-generic"),"target/release/examples/t19-generic",
            ["read","small",10000,4,n],["A","B"]) for n in (1,32)]
    cases.append(("target/t20-profile","target/t20-profile",["multi",4],["page64","page1024"]))
    with (out/"repeat.jsonl").open("w") as f:
        for a,b,args,labels in cases:
            for trial in range(13):
                for i in ([0,1] if not trial else ([0,1,1,0] if trial%2 else [1,0,0,1])):
                    extra=[labels[i]] if len(args)==2 else []
                    measure([a,b][i],labels[i],args+extra,trial,f)

data=[r for r in map(json.loads,(out/"repeat.jsonl").read_text().splitlines()) if r["trial"]]
for k in (1,32):
    for op in ("read","write"):
        vals=[[r["ns_each"] for r in data if r["args"][-1]==k and r["variant"]==v and r["op"]==op]
              for v in ("A","B")]
        a,b=vals
        assert len(a)==len(b)==24
        print("width",k,op,"A/B median ns per key",round(median(a),2),round(median(b),2),
              "delta %",round(100*(median(b)/median(a)-1),2),"pairs B>110%A",sum(y>1.1*x for x,y in zip(a,b)),
              "A/B min-max",[(round(min(v),2),round(max(v),2)) for v in vals])
for v in ("page64","page1024"):
    for op in ("write-batch","consumer","wait","held"):
        rows=[r for r in data if r["variant"]==v and r["op"]==op]
        assert len(rows)==24
        print(v,op,{m:round(median(r[m] for r in rows),2) for m in ("ns","p50","p99","p999")})
