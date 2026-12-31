"""Run paired release binaries with a shared saved startup in an isolated M2 lab."""
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
from pathlib import Path
import re
import subprocess
import sys
import lab as m

R=m.R
root=Path("target/t32").resolve()
point="show ip route "+m.DEST
queries=[point,"show ip fib "+m.DEST,"show interface lan","show system status"]
m.configure("2")


def batch(lab,tag,n,trial,kind,cmds,reps):
    count=len(cmds)
    gate=Barrier(count+1)
    def request(cmd):
        with m.connect(lab.file(R,"sock")) as s:
            gate.wait(10)
            rows=[]
            for _ in range(reps):
                reply,ns=m.call(s,cmd)
                out=reply["output"]
                assert "Ready" in out and ("Static via" in out or cmd in queries[2:]),cmd
                if tag.endswith("T"):
                    rows.append(list(map(int,re.search(r"TRACE (\d+) (\d+) (\d+)",out).groups())))
                else:
                    rows.append([reply["query_ns"],reply["execute_ns"],ns])
            return rows
    with ThreadPoolExecutor(count) as pool:
        jobs=[pool.submit(request,c) for c in cmds]
        before=m.resources(lab)
        start=m.now()
        gate.wait(10)
        samples=sum([j.result() for j in jobs],[])
        span=m.now()-start
        after=m.resources(lab)
    m.emit(tag=tag,n=n,trial=trial,kind=kind,samples=samples,span=span,
           cpu=100*(after["scheduled_ns"]-before["scheduled_ns"])/span,
           rss=after["Rss"],pss=after["Pss"],rate=len(samples)*1e9/span)


def run(n,links,trace):
    with m.sandbox() as lab:
        lab.ip("r2","link set link21 up")
        lab.ip("a","link set eth0 up")
        if links:
            subprocess.run(["ip","-n",lab.ns[R],"-batch","-"],text=True,check=True,
                           input="".join(f"link add d{i} type dummy\n" for i in range(1022)))
        m.nos_lab.ROUTER=root/"B/nos-router"
        lab.start(R)
        config=m.configuration(R).rsplit("\n",1)[0]+"\n"
        if links:
            config+="".join(f"interface d{i}\nmtu 1500\nexit\n" for i in range(1022))
        lab.cli(R,config+m.routes(0,n)+"commit\nsave")
        m.ready(lab,n)
        m.finish(lab,R)
        for trial in range(6):
            for side in ("AB" if trial%2==0 else "BA"):
                tag=side+("T" if trace else "")
                m.nos_lab.ROUTER=root/tag/"nos-router"
                lab.start(R)
                m.ready(lab,n)
                if links:
                    m.wait(lambda:lab.cli(R,"show interface status").count(" Applied")==1024,60)
                assert lab.ip(R,"route show proto 242").count("via ")==n
                m.sleep(.1)
                if trace:
                    batch(lab,tag,n,trial,"stages",[point],256)
                elif links:
                    batch(lab,tag,n,trial,"if1024",[queries[2]]*4,64)
                else:
                    batch(lab,tag,n,trial,"single",[point],256)
                    batch(lab,tag,n,trial,"four",[point]*4,256)
                    batch(lab,tag,n,trial,"mixed",queries,128)
                m.finish(lab,R)

if __name__=="__main__":
    if sys.argv[1]=="links":
        run(1000,True,False)
    else:
        for size in (1000,10000):
            run(size,False,sys.argv[1]=="trace")
