"""RS-T28 M2 fixture with isolated test binaries and extra cold/mixed operations."""
from pathlib import Path
import re,sys
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
import lab as m


def select(tag):
    m.nos_lab.ROUTER=Path("target/t29",tag,"nos-router").resolve(strict=True)


m.select=select
R=m.R


def exercise(tag,n,trial,cold):
    select(tag)
    m.configure("2")
    with m.sandbox() as lab:
        for node in m.NODES:
            lab.start(node)
        for node in ("r2","r3"):
            lab.cli(node,m.configuration(node)+"\ncommit")
        lab.cli(R,m.configuration(R).rsplit("\n",1)[0]+"\n"+m.routes(0,n)+"commit\nsave")
        m.ready(lab,n)
        for i in range(cold):
            m.finish(lab,R)
            for port in ("lan","link12"):
                m.wait(lambda:"state UP" in lab.ip(R,"link show dev "+port))
            lab.start(R)
            m.wait(lambda:"fib_us=" in lab.log(R),90)
            m.ready(lab,n)
            status=lab.cli(R,"show system status")
            log=lab.log(R)
            print(log,status)
            versions=re.findall(r"RIB_BATCH (\d+) (\d+)",log)
            v=int(re.search(r"RIB sync=Ready version=(\d+)",status)[1])
            assert versions and int(versions[-1][0])==v
            assert lab.ip(R,"route show proto 242").count("via ")==n
            assert len(lab.cli(R,"show ip fib").splitlines())==n+3
            m.emit(case="cold",tag=tag,n=n,trial=trial,cycle=i,batches=versions,
                   recoveries=int(re.search(r"recoveries=(\d+)",status)[1]),
                   enobufs="ENOBUFS" in status+log,version=v,
                   losses=int(re.search(r"losses: (\d+)",status)[1]),
                   fib_us=int(re.search(r"fib_us=(\d+)",log)[1]))
        if not cold:
            path=lab.file(R,"sock")
            gate=Barrier(5)
            def read(_):
                with m.connect(path) as sock:
                    gate.wait(timeout=15)
                    samples=[]
                    for _ in range(64):
                        r,ns=m.call(sock,"show ip route 198.18.0.1/32")
                        assert "Static via" in r["output"]
                        samples.append(ns)
                    return samples
            with ThreadPoolExecutor(4) as pool:
                jobs=[pool.submit(read,j) for j in range(4)]
                gate.wait(timeout=15)
                timing=m.change(lab,m.routes(0,1,True),n-1,None)
                samples=[j.result() for j in jobs]
                m.emit(case="mixed",tag=tag,n=n,trial=trial,samples=samples,**timing)
            m.change(lab,m.routes(0,1),n,m.GW)
            for width in (10,100,1000):
                for remove in (True,False):
                    result=m.change(lab,m.routes(0,width,remove),n-width if remove else n,None if remove else m.GW)
                    m.emit(case="batch",width=width,remove=remove,tag=tag,n=n,trial=trial,**result)
        for node in m.NODES:
            m.finish(lab,node)


if __name__=="__main__":
    cmd,tag,*args=sys.argv[1:]
    if cmd=="diff":
        m.compare(tag)
    elif cmd=="soak":
        m.stability(tag,int(args[0]))
    elif cmd=="normal":
        m.run(tag,*map(int,args))
    else:
        exercise(tag,*map(int,args))
