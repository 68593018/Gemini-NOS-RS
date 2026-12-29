"""Drive the unchanged historical core examples and the RS-T11 Route harness."""
import json
import os
from pathlib import Path
import re
import resource
import subprocess as sp
import sys
from perf_lab import emit

BIN = Path("target/perf-bin")


def measure(args, **env):
    usage=lambda:resource.getrusage(resource.RUSAGE_CHILDREN)
    before=usage()
    raw=sp.check_output(args,env=os.environ|env,text=True,stderr=sp.STDOUT,timeout=180)
    after=usage()
    return raw,dict(cpu_s=after.ru_utime-before.ru_utime+after.ru_stime-before.ru_stime,
                    voluntary=after.ru_nvcsw-before.ru_nvcsw,involuntary=after.ru_nivcsw-before.ru_nivcsw)


def core(quick):
    def run(version,case,n,sub,trial):
        feature="bench-profile" if case=="P5-lock" else "bench-metrics"
        raw,usage=measure([BIN/version/feature/"core-bench",case,str(n),"1" if case=="P1-single" else "64",str(sub)])
        rows=list(map(json.loads,raw.splitlines()))
        peak=rows.pop()["peak_kib"]
        for row in rows:
            emit(case=case,variant=version,n=n,sub=sub,trial=trial,peak=peak,**usage,**row)

    if not quick:
        for case in ["P5-read","P5-lock"]:
            for n,reps in [(100000,48),(1000000,12)]:
                for trial in range(reps+1):
                    order=["ABC","CBA","BCA","ACB","CAB","BAC"][trial%6]
                    for v in order:
                        run(["T7","T8","T15"]["ABC".index(v)],case,n,0,trial)
    for trial in range(4):
        for case in ["P1-single","P1-batch","P5-read","P5-random","P5-hot","P2-B","P2-C"]:
            run("T15",case,10000 if quick or case=="P5-read" else 100000,
                int(case!="P5-read"),trial)
        if not quick:
            for size in [1,64]:
                for readers in [0,1,2,4]:
                    raw,usage=measure([BIN/"T15/data-bench","batch","100000",str(size),"0",str(readers)])
                    values=list(map(int,raw.strip().split(",")))
                    assert values[6:]==[100000,*([(100000+size-1)//size]*2),0,0,0,0]
                    emit(case="data",n=100000,trial=trial,batch=size,k=readers,
                         writes_s=1e14/values[0],reads_s=1e14*max(1,readers)/values[1],values=values,**usage)


def route(quick):
    for n in ([100] if quick else [100,1000,10000,50000,100000]):
        for d in ([1] if quick else [1,10,100,1000]):
            for trial in range(4):
                for variant in (["A"] if quick else ["A","trace"]):
                    binary=Path("target/release/examples/route-scale") if variant=="A" else BIN/"trace/route-scale"
                    raw,usage=measure([binary],T15_STATIC=str(n),T15_DIRECT=str(d))
                    assert "PASS V39" in raw
                    print(raw)
                    phases={}
                    for line in raw.splitlines():
                        if line.startswith("TRACE "):
                            phases.update({k:int(v) for k,v in re.findall(r"(\w+)=(\d+)",line)})
                        if " us=" in line:
                            fields={k:int(v) for k,v in re.findall(r"(\w+)=(\d+)",line)}
                            emit(case=line.split()[0],variant=variant,n=n,d=d,trial=trial,**usage,**fields,**phases)
                            phases={}


if __name__=="__main__":
    {"core":core,"route":route}[sys.argv[1]](sys.argv[2]=="quick")
