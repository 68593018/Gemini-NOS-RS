"""Run with tools/t30/r2/net.sh. Each trial starts from the same saved Startup."""
import hashlib
import ipaddress
import re
import sys
import subprocess as sp
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from threading import Event, Barrier, Thread
import lab as m
from perf_uds import frame, receive_frame

R=m.R
root=Path("target/t33").resolve()
rib="show ip route"
fib="show ip fib"
mix=[rib,fib]*2
point=rib+" "+m.DEST
m.configure("2")

def query(s,cmd,slow=False,dynamic=False):
    last=None
    t=m.now()
    s.sendall(frame(cmd))
    count=pages=0
    first=None
    while True:
        r=receive_frame(s)
        first=first or m.now()-t
        assert r["id"]==1
        if dynamic and pages and not r["ok"]:
            assert not r.get("more") and r["error"]==("RIB unavailable" if cmd==rib else "FIB unavailable")
            return None
        assert r["ok"],r["error"]
        if dynamic and r["output"]:
            text=r["output"].partition("\n")[2] if pages==0 else r["output"]
            if text:
                begin=ipaddress.ip_network(text.partition(" ")[0])
                assert last is None or last<begin
                last=ipaddress.ip_network(text.rpartition("\n")[2].partition(" ")[0])
        if cmd in (rib,fib):
            assert r["output"].startswith(("RIB ","FIB "))==(pages==0)
        pages+=1
        count+=r["output"].count(" Static via ")
        if slow:
            m.sleep(len(r["output"])/16000000)
        if not r.get("more"):
            return [first,m.now()-t,r["query_ns"],r["execute_ns"],pages,count]

def batch(lab,meta,kind,commands,reps):
    path=lab.file(R,"sock")
    gate=Barrier(len(commands)+1)
    def worker(cmd):
        with m.connect(path) as s:
            gate.wait(10)
            return [query(s,cmd,kind=="P8") for _ in range(reps)]
    stop=Event()
    proc=Path("/proc",str(lab.pid(R)),"smaps_rollup")
    def monitor():
        while not stop.is_set():
            peak.append(int(re.search(r"Rss:\s+(\d+)",proc.read_text())[1]))
            stop.wait(.001)
    with ThreadPoolExecutor(len(commands)) as pool:
        jobs=[pool.submit(worker,c) for c in commands]
        before=m.resources(lab)
        peak=[]
        sampler=Thread(target=monitor)
        sampler.start()
        try:
            start=m.now()
            gate.wait(10)
            rows=sum([j.result() for j in jobs],[])
            span=m.now()-start
        finally:
            stop.set()
            sampler.join()
        after=m.resources(lab)
    if commands[0] in (rib,fib):
        assert all(row[-1]==meta["n"] for row in rows)
        assert all(row[-2]==(1 if meta["tag"][0]=="A" else (meta["n"]+257)//256) for row in rows)
    m.emit(**meta,kind=kind,rows=rows,rate=1e9*len(rows)/span,
           cpu=100*(after["scheduled_ns"]-before["scheduled_ns"])/span,
           rss=after["Rss"],pss=after["Pss"],peak=max([before["Rss"],after["Rss"],*peak])-before["Rss"])

def display(lab,meta,cmd):
    t=m.now()
    p=sp.Popen(lab.command(R)+["-c",cmd],stdout=sp.PIPE)
    header=p.stdout.readline()
    assert header.startswith((b"RIB ",b"FIB "))
    first=m.now()-t
    h=hashlib.sha256()
    lines=0
    for b in iter(lambda:p.stdout.read(16384),b""):
        h.update(b)
        lines+=b.count(b"\n")
    assert p.wait()==0 and lines==meta["n"]+2,lines
    m.emit(**meta,kind="display-"+cmd.split()[-1],first=first,total=m.now()-t,digest=h.hexdigest())
    return h.digest()

def short_config(lab,meta):
    with m.connect(lab.file(R,"sock")) as s:
        for _ in range(32):
            for cmd in ("configure terminal","abort"):
                reply,ns=m.call(s,cmd)
                m.emit(**meta,kind=cmd,total=ns,execute=reply["execute_ns"])

def bounded(lab,meta):
    path=lab.file(R,"sock")
    pos=len(lab.log(R))
    with m.connect(path) as s:
        s.sendall(frame(fib))
        assert receive_frame(s)["more"]
        m.sleep(.2)
        partial=lab.log(R)[pos:].count("PAGE33")
        m.sleep(.3)
        assert lab.log(R)[pos:].count("PAGE33")==partial
    m.sleep(.1)
    final=lab.log(R)[pos:].count("PAGE33")
    assert 1<=partial<=final<40
    m.emit(**meta,kind="bounded",partial=partial,final=final)

def mutations(lab,meta):
    n=meta["n"]
    path=lab.file(R,"sock")
    start=Barrier(5)
    stop=Event()
    def worker(cmd):
        with m.connect(path) as s:
            start.wait(10)
            count=0
            failed=0
            while not stop.is_set():
                if query(s,cmd,dynamic=True) is None:
                    failed+=1
                else:
                    count+=1
            return count,failed
    with ThreadPoolExecutor(4) as pool:
        jobs=[pool.submit(worker,c) for c in mix]
        start.wait(10)
        try:
            with m.connect(path) as s:
                m.call(s,m.EDIT.strip())
                def change(case,edit,target):
                    for line in edit.strip().splitlines():
                        m.call(s,line)
                    t=m.now()
                    out,commit=m.call(s,"commit")
                    ver=re.search(r"version=(\d+)",out["output"])[1]
                    while True:
                        state=m.call(s,"show system status")[0]["output"]
                        v=re.search(r"RIB sync=Ready version=(\d+) config=Some\((\d+)\)",state)
                        if v and v[2]==ver and f"Forwarding sync=Ready route=Ready rib=Some({v[1]}) owned={target} " in state:
                            break
                        assert m.now()-t<60e9,state[:500]
                        m.sleep(.0003)
                    m.emit(**meta,kind=case,commit=commit,visible=m.now()-t)
                for _ in range(10):
                    change("P6-del",m.routes(0,1,True),n-1)
                    change("P6-add",m.routes(0,1),n)
                for _ in range(2):
                    change("P7-del",m.routes(0,32,True),n-32)
                    change("P7-add",m.routes(0,32),n)
            for op,edit,count,gw in [
                ("prepare","interface link12\nip address 10.0.42.1/30",n,m.GW),
                ("P6-mod",m.routes(0,1,True)+m.routes(0,1).replace(m.GW,m.ALT),n,m.ALT),
                ("P12-down","interface link12\nshutdown",0,None),
                ("P12-up","interface link12\nno shutdown",n,m.ALT)]:
                result=m.change(lab,edit,count,gw)
                m.emit(**meta,kind=op,commit=result["commit"],visible=result["fib"],kernel=result["confirmed"])
        finally:
            stop.set()
        totals=[j.result() for j in jobs]
        assert min(v[0] for v in totals)>0
        m.emit(**meta,kind="writers",readers=totals)

def cancel(lab,meta):
    path=lab.file(R,"sock")
    m.sleep(.02)
    fd=Path("/proc",str(lab.pid(R)),"fd")
    base=len(list(fd.iterdir()))
    for _ in range(5):
        s=m.connect(path)
        s.sendall(frame(fib))
        r=receive_frame(s)
        assert bool(r.get("more"))==(meta["tag"]=="B")
        t=m.now()
        s.close()
        while len(list(fd.iterdir()))>base:
            assert m.now()-t<2e9
            m.sleep(.0001)
        m.emit(**meta,kind="P9",release=m.now()-t)

def pause(lab,meta):
    path=lab.file(R,"sock")
    base=m.resources(lab)
    with m.connect(path) as s:
        s.sendall(frame(fib))
        m.sleep(.15)
        check=m.resources(lab)
        assert check["fd"]>base["fd"]
        with m.connect(path) as other:
            assert "Static via" in m.call(other,point)[0]["output"]
        result=m.change(lab,m.routes(0,1,True),meta["n"]-1,None)
        m.sleep(5.3)
        end=m.resources(lab)
        assert end["fd"]<=base["fd"]
        m.emit(**meta,kind="pause",before=base,blocked=check,end=end,write=result["fib"])
    with m.connect(path) as s:
        s.sendall(frame(fib))
        assert receive_frame(s)["more"]
        m.emit(**meta,kind="stop",shutdown=m.finish(lab,R))

def consistent(lab,n):
    m.ready(lab,n)
    with m.connect(lab.file(R,"sock")) as s:
        for prefix in ("10.0.12.0/30","192.168.1.0/24"):
            for cmd in (rib,fib):
                m.wait(lambda: " Connected via " in m.call(s,cmd+" "+prefix)[0]["output"],10)
    print("confirmed",n,"static and both connected prefixes",lab.ip(R,"route show proto kernel"))

def run(n,mode):
    with m.sandbox() as lab:
        lab.ip("r2","link set link21 up")
        lab.ip("a","link set eth0 up")
        m.nos_lab.ROUTER=root/"B/nos-router"
        m.nos_lab.CLIENT=root/"B/nos-cli"
        lab.start(R)
        lab.cli(R,m.configuration(R).rsplit("\n",1)[0]+"\n"+m.routes(0,n)+"commit\nsave")
        consistent(lab,n)
        m.finish(lab,R)
        digests={}
        for trial in range(1 if mode in ("smoke","pause") else 6):
            for side in ("B" if mode=="pause" else "AB" if trial%2==0 else "BA"):
                tag=side+("T" if mode=="trace" else "")
                meta=dict(tag=tag,n=n,trial=trial)
                m.nos_lab.ROUTER=root/tag/"nos-router"
                m.nos_lab.CLIENT=root/side/"nos-cli"
                lab.start(R)
                consistent(lab,n)
                m.sleep(.08)
                if mode=="pause":
                    pause(lab,meta)
                    return
                if mode=="trace":
                    for name,cmd in [("P1",rib),("P2",fib)]:
                        offset=len(lab.log(R))
                        batch(lab,meta,name,[cmd],5)
                        m.sleep(.01)
                        trace=lab.log(R)[offset:]
                        reads=re.findall(r"PAGE33 (\d+) (\d+) (\d+)",trace)
                        sends=re.findall(r"SEND33 (\d+) (\d+)",trace)
                        assert len(reads)==len(sends)>0,(len(reads),len(sends))
                        m.emit(**meta,kind=name+"-trace",reads=reads,sends=sends)
                    if tag=="BT" and n==10000:
                        bounded(lab,meta)
                else:
                    for name,cmds,reps in [
                        ("P5",mix,6),("P1",[rib],12),("P2",[fib],12),
                        ("P3",[rib]*4,6),("P4",[fib]*4,6),("P8",[fib],2),
                        ("P10",[point],128),("P10-fib",[fib+" "+m.DEST],128),
                        ("candidate",[rib+" candidates"],3),("report",["show ip forwarding status"],3)]:
                        batch(lab,meta,name,cmds,reps)
                    for cmd in (rib,fib):
                        digest=display(lab,meta,cmd)
                        assert digests.setdefault(cmd,digest)==digest
                    short_config(lab,meta)
                    cancel(lab,meta)
                    mutations(lab,meta)
                m.finish(lab,R)
                if "10.0.42.1/30" in lab.ip(R,"address show dev link12"):
                    lab.ip(R,"address del 10.0.42.1/30 dev link12")
if __name__=="__main__":
    for n in ([10000] if sys.argv[1]=="pause" else [1000] if sys.argv[1]=="smoke" else [1000,10000]):
        run(n,sys.argv[1])
