"""Release measurements in disposable RS-T14 labs. Run through verify-perf.sh."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from pathlib import Path
import ipaddress
import json
import os
import re
import subprocess as sp
import sys
import tempfile
import time

import nos_lab
from verify_router import Lab, NODES, EDIT, DEST, initial, ping, wait, configuration
from perf_uds import incomplete, connect, frame, receive, call
from threading import Event, Barrier

clock = time.monotonic
R = "r1"


def emit(**data):
    print("DATA", json.dumps(dict(at=time.time(), **data)), flush=True)


@contextmanager
def sandbox():
    with tempfile.TemporaryDirectory() as temp:
        lab = Lab(Path(temp)/"lab", True)
        lab.setup()
        try:
            yield lab
        finally:
            for p in lab.children.values():
                if p.poll() is None:
                    p.terminate()
                    try:
                        p.wait(timeout=60)
                    except sp.TimeoutExpired:
                        p.kill()
                        p.wait()
            lab.destroy()


def resources(lab, node=R):
    proc = Path("/proc", str(lab.pid(node)))
    return proc_stats(proc, Path("/run/netns", lab.ns[node]))


def proc_stats(proc, ns=None):
    mem = (proc/"smaps_rollup").read_text()
    result = {k: int(v) for k, v in re.findall(r"^(Rss|Pss|Private_Dirty):\s+(\d+)", mem, re.M)}
    tasks = list((proc/"task").iterdir())
    stats = []
    switches = 0
    for task in tasks:
        assert ns is None or (task/"ns/net").samefile(ns)
        switches += sum(map(int,re.findall(r"ctxt_switches:\s+(\d+)",(task/"status").read_text())))
        stats.append(list(map(int, (task/"schedstat").read_text().split())))
    cpu = sum(map(int, (proc/"stat").read_text().split()[13:15]))/os.sysconf("SC_CLK_TCK")
    return dict(result, threads=len(tasks), switches=switches, fd=len(list((proc/"fd").iterdir())), cpu_s=cpu,
                scheduled_ns=sum(s[0] for s in stats), wait_ns=sum(s[1] for s in stats), slices=sum(s[2] for s in stats))


def routes(start, end, remove=False):
    return "".join(("no " if remove else "") +
                   f"ip route {ipaddress.IPv4Address(0xc6120000+i)}/32 10.0.12.2\n"
                   for i in range(start, end))


def soak(n, seconds):
    with sandbox() as lab, ThreadPoolExecutor(8) as pool:
        initial(lab)
        def cli(cmd):
            return lab.cli(R, cmd)
        cli(EDIT+routes(0,n)+"commit\nsave")
        wait(lambda: cli("show ip fib").count("protocol=242")==n+1, 90)
        start = clock()
        i = 0
        while clock()-start < seconds:
            t = clock()
            jobs = [pool.submit(cli, q) for q in ["show ip route", "show ip fib",
                    "show ip route "+DEST, "show ip fib "+DEST] * (2 if n>=1000 else 1)]
            cli(EDIT+routes(n,n+1)+"interface lan\nmtu 1490\nip address 172.31.0.1/24\nexit\ncommit")
            assert all("Static" in j.result() for j in jobs)
            key = str(ipaddress.IPv4Address(0xc6120000+n))+"/32"
            wait(lambda: "protocol=242" in cli("show ip fib "+key) and
                 "172.31.0.1/24" in lab.ip(R,"-4 addr show lan"))
            cli("rollback")
            wait(lambda: "not found" in cli("show ip fib "+key) and
                 "172.31.0.1/24" not in lab.ip(R,"-4 addr show lan"))
            cli("save")
            if i%10==0:
                ping(lab)
                rib = cli("show ip route").count("ifindex=")
                fib = cli("show ip fib").count("table=254")
                assert rib==fib==n+3
                emit(case="soak", n=n, cycle=i, elapsed=clock()-start, rib=rib, fib=fib,
                     status=cli("show system status"), **resources(lab))
            i+=1
            time.sleep(max(0, 1-(clock()-t)))
        ping(lab)
        emit(case="finish", n=n, cycles=i, elapsed=clock()-start, **resources(lab))
        for node in NODES:
            lab.stop(node)
            emit(case="soak_shutdown", node=node, log=lab.log(node))
            assert "proto 242" not in lab.ip(node,"route")


def failure():
    with sandbox() as lab:
        lab.ip("r2","link set link21 up")
        lab.start(R)
        cli = lambda q: lab.cli(R,q)
        cmd = "show ip forwarding failures"
        cli(configuration(R)+"\ncommit")
        wait(lambda: "protocol=242" in cli("show ip fib"))
        lab.ip(R,"route del 10.0.12.0/30")
        cli(EDIT+routes(0,1)+"commit")
        wait(lambda: '198.18.0.0/32 Failed("Kernel(' in cli(cmd))
        assert "not found" in cli("show ip fib 198.18.0.0/32")
        emit(case="kernel_install", report=cli(cmd), kernel=lab.ip(R,"route"))
        lab.ip(R,"route add 10.0.12.0/30 dev link12 scope link")
        wait(lambda: "protocol=242" in cli("show ip fib 198.18.0.0/32"))
        lab.ip(R,"route add 198.18.0.1/32 dev link12 metric 4242")
        cli(EDIT+routes(1,2)+"commit")
        wait(lambda: "198.18.0.1/32 Conflict" in cli(cmd))
        emit(case="foreign", report=cli(cmd), kernel=lab.ip(R,"route"))
        lab.stop(R)
        assert "metric 4242" in lab.ip(R,"route")


def ready(lab, n, node=R):
    def synced():
        state = lab.cli(node,"show system status")
        return state.count("sync=Ready")==3 and f"owned={n} " in state and (
            re.search(r"RIB sync=Ready version=(\d+)",state)[1] ==
            re.search(r"rib=Some\((\d+)\)",state)[1])
    wait(synced, 90)


def check_routes(lab,n):
    start_check=clock()
    retries=0
    while True:
        try:
            exact(lab,n)
            if retries:
                emit(case="recovered",n=n,retries=retries,seconds=clock()-start_check)
            return
        except AssertionError:
            emit(case="transient",n=n,status=lab.cli(R,"show system status"))
            if clock()-start_check>30:
                raise
            retries+=1
            time.sleep(.1)


def exact(lab,n):
    expected = {str(ipaddress.IPv4Address(0xc6120000+i)) for i in range(n)}
    rows = json.loads(lab.ip(R,"-j -4 route show table main"))
    actual = {row["dst"].split("/")[0] for row in rows if row.get("gateway")=="10.0.12.2"
              and str(row["protocol"])=="242" and row["dev"]=="link12" and row["metric"]==4242}
    assert actual==expected and len(rows)==n+2
    for q in ["show ip route","show ip fib"]:
        out = lab.cli(R,q)
        assert out.count("ifindex=")==n+2
        assert {line.split("/")[0] for line in out.splitlines()
                if " Static via 10.0.12.2 dev link12 " in line}==expected


def seed(lab,n):
    lab.ip("r2","link set link21 up")
    lab.start(R)
    if n:
        lab.cli(R,configuration(R).rsplit("\n",1)[0]+"\n"+routes(0,n)+"commit\nsave")
        ready(lab,n)
        check_routes(lab,n)
    else:
        lab.cli(R,"save")
    lab.stop(R)


def start(lab,n,meta,idle):
    lab.start(R)
    rows = n+2 if n else 0
    wait(lambda: f"confirmed_rows={rows} " in lab.log(R),90)
    fields = {k:int(v) for k,v in re.findall(r"\b(\w+_us|tasks|confirmed_rows)=(\d+)",lab.log(R))}
    if n:
        check_routes(lab,n)
    else:
        assert not lab.ip(R,"route")
    before = lab.cli(R,"show system status")
    time.sleep(.15)
    initial_usage = resources(lab)
    t = clock()
    time.sleep(idle)
    usage = resources(lab)
    elapsed = clock()-t
    after = lab.cli(R,"show system status")
    with sp.Popen(lab.command(R), stdin=sp.PIPE, stdout=sp.PIPE, text=True) as client:
        client.stdin.write("show version\n")
        client.stdin.flush()
        assert client.stdout.readline().startswith("nos-router ")
        cli = proc_stats(Path("/proc", str(client.pid)))
        client.stdin.close()
        assert client.wait(timeout=5)==0
    emit(case="startup", **meta, **fields, **usage, cli=cli, initial=initial_usage,
         idle_s=elapsed, idle_cpu_s=usage["cpu_s"]-initial_usage["cpu_s"], before=before, after=after)


def trace_totals(log,meta,label):
    from collections import Counter
    total=Counter()
    starts={}
    for line in log.splitlines():
        if not line.startswith("TRACE "):
            continue
        data={k:int(v) for k,v in re.findall(r"(\w+)=(\d+)",line)}
        if "rib_at" in data:
            starts[data["version"]]=data["rib_at"]
        start=starts.get(data.get("version"))
        if start is not None:
            if "observed_at" in data and data["observed_at"]>=start:
                total.setdefault("dispatch_ns",data["observed_at"]-start)
            if "confirmed_at" in data:
                total.setdefault("rib_fib_ns",data["confirmed_at"]-start)
                del starts[data["version"]]
        for key in ("links","addresses","query","send","copy","clone"):
            if key+"_ns" in data:
                total[key+"_count"]+=1
        for key,value in data.items():
            if key.endswith("_ns") or key in ("requests","rows","runtime_us"):
                total[key]+=value
        if "requests" in data and data["requests"]:
            total["writing_passes"]+=1
            for key in ["query_ns","plan_ns","write_ack_ns","readback_ns","confirm_ns"]:
                total["active_"+key]+=data[key]
    if label=="startup":
        # Initial empty versions can precede the final product confirmation.
        total.pop("dispatch_ns",None)
        total.pop("rib_fib_ns",None)
    if label.startswith("show ") and "execute_ns" in total:
        total["nonquery_ns"]=total["execute_ns"]-total["business_ns"]
    emit(case="phase "+label,**meta,**total)


def trace(lab,meta,label):
    log = lab.log(R)
    trace_totals(log,meta,label)
    print("TRACE_BEGIN",meta,label)
    print(log)
    print("TRACE_END")
    lab.offset[R] += len(log)


def product(sizes, rounds, diagnostic=False):
    for n in sizes:
        with sandbox() as lab:
            seed(lab,n)
            for trial in range(rounds+1):
                meta = dict(n=n,trial=trial,variant="trace" if diagnostic else "A")
                start(lab,n,meta,.1 if diagnostic else 4.4)
                if diagnostic:
                    trace(lab,meta,"startup")
                    for cmd in ["show ip route","show ip fib","show running-config","show startup-config"]:
                        t=clock()
                        result=sp.run(lab.command(R)+["-c",cmd],capture_output=True,check=True)
                        err=result.stderr.decode()
                        emit(case=cmd, **meta, ms=(clock()-t)*1000, client=err,
                             decode_ns=int(re.search(r"decode_ns=(\d+)",err)[1]))
                        trace(lab,meta,cmd)
                if n:
                    for d in sorted({1,n//100,n//10,n}):
                        for remove in [True,False]:
                            cli = lambda cmd: lab.cli(R,cmd)
                            count = n-d if remove else n
                            editing=clock()
                            with connect(lab.file(R,"sock")) as session:
                                call(session,"configure terminal")
                                for line in routes(n-d,n,remove).splitlines():
                                    call(session,line)
                                usage=resources(lab)
                                t=clock()
                                reply,ns=call(session,"commit")
                                version=re.search(r"version=(\d+)",reply["output"])[1]
                                rib_time=None
                                while True:
                                    state=call(session,"show system status")[0]["output"]
                                    end=clock()
                                    assert end-t<90,state
                                    rib=re.search(r"RIB sync=Ready version=(\d+) config=Some\("+version+r"\)",state)
                                    if rib:
                                        rib_time=rib_time or end
                                        if f"Forwarding sync=Ready route=Ready rib=Some({rib[1]}) owned={count} " in state:
                                            break
                                    time.sleep(.001)
                            used=resources(lab)
                            check_routes(lab,count)
                            emit(case="withdraw" if remove else "install", **meta, delta=d,
                                 edit_ms=1000*(t-editing),commit_ms=ns/1e6,rib_ms=1000*(rib_time-t),
                                 confirmed_ms=1000*(end-t),checked_ms=1000*(clock()-t),
                                 rate_s=d/(end-t), cpu_s=used["cpu_s"]-usage["cpu_s"],
                                 status=cli("show system status"))
                            if diagnostic:
                                trace(lab,meta,("withdraw" if remove else "install")+str(d))
                if diagnostic:
                    lab.cli(R,EDIT+"interface lan\nmtu 1488\nexit\ncommit\nsave")
                    wait(lambda:"mtu=1488" in lab.cli(R,"show interface lan"))
                    lab.cli(R,"rollback")
                    trace(lab,meta,"config")
                lab.stop(R)
                assert "proto 242" not in lab.ip(R,"route")


def transaction(lab,meta):
    with connect(lab.file(R,"sock")) as s, connect(lab.file(R,"sock")) as stale:
        def action(q, label):
            reply, ns = call(s,q)
            emit(case=label,**meta,ms=ns/1e6,execute_ns=reply["execute_ns"])
        action("configure terminal","begin")
        action("abort","abort")
        call(stale,"configure terminal")
        call(stale,"interface probe27")
        call(stale,"mtu 1450")
        action("configure terminal","begin_edit")
        call(s,"interface probe27")
        call(s,"mtu 1451")
        call(s,"exit")
        action(routes(10001,10002).strip(),"edit")
        action("commit","commit")
        stale.sendall(frame("commit"))
        reply=receive(stale)
        assert not reply["ok"] and "Conflict" in reply["error"]
        emit(case="conflict", **meta, error=reply["error"])
        action("rollback","rollback")
        action("save","save")
    if meta["n"]:
        ready(lab,meta["n"])
        check_routes(lab,meta["n"])


def query(lab,meta,cmd,k,reps):
    gate=Barrier(k)
    def worker(i):
        samples=[]
        with connect(lab.file(R,"sock")) as s:
            gate.wait(timeout=15)
            for j in range(reps):
                reply,ns=call(s,cmd,j+1)
                assert "not found" not in reply["output"]
                if cmd in ("show ip route","show ip fib"):
                    assert reply["output"].count("ifindex=")==meta["n"]+2
                work=reply["execute_ns"]
                business=reply["query_ns"]
                samples.append([ns,business,work-business,ns-work,len(reply["output"].encode())])
        return samples
    t=clock()
    with ThreadPoolExecutor(k) as pool:
        samples=[s for batch in pool.map(worker,range(k)) for s in batch]
    emit(case=cmd, **meta, k=k, samples=samples, rate_s=len(samples)/(clock()-t), **resources(lab))


def management(sizes,rounds):
    for n in sizes:
        with sandbox() as lab:
            seed(lab,n)
            lab.start(R)
            ready(lab,n)
            for trial in range(rounds+1):
                meta=dict(n=n,trial=trial)
                for cmd in ["show running-config","show startup-config"]:
                    query(lab,meta,cmd,1,5)
                if n:
                    for cmd in ["show ip route","show ip fib"]:
                        for k in [1,4,8,16]:
                            query(lab,meta,cmd+" 198.18.0.0/32",k,20)
                            query(lab,meta,cmd,k,4)
            if n==10000:
                time.sleep(.2)
                fds=resources(lab)["fd"]
                with connect(lab.file(R,"sock")) as slow:
                    slow.sendall(frame("show ip fib"))
                    time.sleep(5.5)
                    parts=[]
                    while chunk:=slow.recv(65536):
                        parts.append(chunk)
                    data=b"".join(parts)
                    size=int.from_bytes(data[:4],"big")
                    assert incomplete(data)
                    emit(case="timeout",n=n,bytes=len(data),expected=size)
                with connect(lab.file(R,"sock")) as gone:
                    gone.sendall(frame("show ip route"))
                wait(lambda: resources(lab)["fd"]==fds,5)
                check_routes(lab,n)
            lab.stop(R)


def limits():
    with sandbox() as lab:
        lab.start(R)
        with connect(lab.file(R,"sock")) as s:
            call(s,"configure terminal")
            for line in routes(0,16384).splitlines():
                call(s,line)
            assert call(s,"show candidate-config")[0]["output"].count("ip route ")==16384
            s.sendall(frame(routes(16384,16385).strip()))
            response=receive(s)
            assert not response["ok"] and "route limit" in response["error"]
            call(s,"abort")
            emit(case="limit",response=response,version=call(s,"show version")[0])
        lab.stop(R)


def interfaces(sizes,rounds,diagnostic):
    for n in sizes:
        with sandbox() as lab:
            def batch(lines):
                sp.run(["ip","-n",lab.ns[R],"-batch","-"],input="\n".join(lines)+"\n",
                       check=True,text=True)
            batch(f"link add d{i} type dummy" for i in range(n))
            cli=lambda q: lab.cli(R,q)
            for trial in range(rounds+1):
                meta=dict(n=n,trial=trial,variant="trace" if diagnostic else "A")
                lab.start(R)
                wait(lambda:"fib_us=" in lab.log(R))
                assert cli("show interface").count("ifindex=")==n+3
                emit(case="discover", **meta, **resources(lab), log=lab.log(R))
                query(lab,meta,"show interface d0",1,20)
                def settled(label):
                    # Lost invalidates the table. Empty output is never convergence.
                    view=cli("show interface")
                    rows=[line for line in view.splitlines() if re.match(r"d\d+ ifindex=",line)]
                    if "sync=Ready" not in view or len(rows)!=n:
                        return False
                    up=label in ("up","addr")
                    addressed=label in ("addr","down")
                    admin="admin=Up" if up else "admin=Down"
                    if not all(admin in row and ("ipv4=172." in row)==addressed for row in rows):
                        return False
                    rib=cli("show ip route")
                    return ("sync=Ready" in rib and rib.count(" Connected ")==(n if label=="addr" else 0)
                            and cli("show system status").count("sync=Ready")==3)

                for label,lines in [
                    ("up",[f"link set d{i} up" for i in range(n)]),
                    ("addr",[f"addr add 172.{16+i//256}.{i%256}.1/24 dev d{i}" for i in range(n)]),
                    ("down",[f"link set d{i} down" for i in range(n)]),
                    ("flush",[f"addr del 172.{16+i//256}.{i%256}.1/24 dev d{i}" for i in range(n)])]:
                    t=clock()
                    batch(lines)
                    sent=clock()
                    wait(lambda:settled(label),90)
                    emit(case=label, **meta, ms=(clock()-t)*1000, batch_ms=(sent-t)*1000,
                         status=cli("show system status"), **resources(lab))
                for cmd,expect in [("no shutdown\nmtu 1480","admin=Up"),("shutdown\nmtu 1500","admin=Down")]:
                    t=clock()
                    cli(EDIT+"interface d0\n"+cmd+"\nexit\ncommit")
                    def applied():
                        view=cli("show interface")
                        return ("sync=Ready" in view and view.count("ifindex=")==n+3 and
                                any(line.startswith("d0 ifindex=") and expect in line and
                                    "mtu="+cmd[-4:] in line and "Applied" in line
                                    for line in view.splitlines()))
                    wait(applied)
                    emit(case=expect,**meta,ms=(clock()-t)*1000,**resources(lab))
                if diagnostic:
                    trace(lab,meta,"interface")
                lab.stop(R)


def select_variant(variant):
    directory = Path("target/perf-bin").resolve()
    if variant in ("B","C"):
        os.environ["T15_WORKERS"]=str("ABC".index(variant))
        directory=directory/"multi"
    elif variant=="trace":
        directory=directory/"trace"
    else:
        directory=nos_lab.BIN
    nos_lab.ROUTER=directory/"nos-router"
    nos_lab.CLIENT=(directory if variant=="trace" else nos_lab.BIN)/"nos-cli"


@contextmanager
def background(lab,k):
    done=Event()
    gate=Barrier(k+1)
    stats=[]
    def reader(i):
        count=0
        gate.wait(timeout=10)
        while not done.is_set():
            result=sp.run(lab.command(R),input=b"show ip route\nshow ip fib\n",
                          stdout=sp.DEVNULL,capture_output=False,timeout=30)
            result.check_returncode()
            count+=2
        return count
    with ThreadPoolExecutor(max(1,k)) as pool:
        jobs=[pool.submit(reader,i) for i in range(k)]
        gate.wait(timeout=10)
        time.sleep(.06)
        try:
            yield stats
        finally:
            done.set()
            stats.extend(j.result() for j in jobs)


def mixed(lab,meta,k):
    n=meta["n"]
    for cmd,expect in [("shutdown",0),("no shutdown",n)]:
        cpu=resources(lab)
        with background(lab,k) as reads:
            with connect(lab.file(R,"sock")) as s:
                for line in ["configure terminal","interface link12",cmd,"exit"]:
                    call(s,line)
                t=clock()
                reply,ns=call(s,"commit")
                version=re.search(r"version=(\d+)",reply["output"])[1]
                seen={}
                while True:
                    state=call(s,"show system status")[0]["output"]
                    now=1000*(clock()-t)
                    assert now<90000,state
                    def mark(key):
                        seen.setdefault(key,now)
                    if "Running version="+version+"\n" in state:
                        mark("running_ms")
                    if f"Interface sync=Ready config=Some({version})" in state and "link12 Applied" in state:
                        mark("interface_ms")
                    rib=re.search(r"RIB sync=Ready version=(\d+) config=Some\("+version+r"\)",state)
                    if rib and "interface_ms" in seen:
                        ribver=rib[1]
                        if "rib_ms" not in seen:
                            prefix=call(s,"show ip route 198.18.0.0/32")[0]["output"]
                            if (" Static via " in prefix)==bool(expect):
                                seen["rib_ms"]=1000*(clock()-t)
                        if "rib_ms" in seen and f"Forwarding sync=Ready route=Ready rib=Some({ribver}) owned={expect} " in state:
                            seen["fib_ms"]=1000*(clock()-t)
                            break
                    time.sleep(.002)
                call(s,"save")
        used=resources(lab)
        if expect:
            check_routes(lab,n)
        else:
            assert "proto 242" not in lab.ip(R,"route")
            assert " Static " not in lab.cli(R,"show ip route")
        emit(case=cmd,k=k, **meta, **seen,checked_ms=(clock()-t)*1000,commit_ms=ns/1e6,stats=state,reads=reads,
             before=cpu,after=used,cpu_s=used["cpu_s"]-cpu["cpu_s"])


def stop_experiment(lab,node,variant,trial):
    try:
        lab.stop(node)
    except AssertionError:
        log=lab.log(node)
        if variant not in ("B", "C") or not re.search(r"remaining_tasks=[1-9]",log):
            raise
        assert not lab.file(node,"sock").exists() and not lab.pid(node)
        emit(case="failure", variant=variant, trial=trial, node=node, log=log)
        return False
    return True


def runtime(n,rounds):
    with sandbox() as lab:
        seed(lab,n)
        saved=lab.file(R,"bin").read_bytes()
        for trial in range(rounds+1):
            for variant in ["ABC","CBA","BCA","ACB","CAB","BAC"][trial%6]:
                select_variant(variant)
                meta=dict(n=n,trial=trial,variant=variant)
                lab.file(R,"bin").write_bytes(saved)
                start(lab,n,meta,2.2)
                for k in [1,4]:
                    query(lab,meta,"show ip fib",k,8)
                for k in ([0,4] if trial%2 else [4,0]):
                    mixed(lab,meta,k)
                stop_experiment(lab,R,variant,trial)
                assert not lab.ip(R,"route").count("proto 242")
    select_variant("A")


def instances(count,trial,variant):
    from contextlib import ExitStack
    select_variant(variant)
    with ExitStack() as stack, ThreadPoolExecutor(count) as pool:
        labs=[stack.enter_context(sandbox()) for _ in range((count+2)//3)]
        nodes=[(l,node) for l in labs for node in NODES][:count]
        if count==1:
            labs[0].ip("r2","link set link21 up")
        gate=Barrier(count)
        def launch(item):
            l,node=item
            gate.wait(timeout=10)
            t=clock()
            l.start(node)
            cli=clock()
            l.cli(node,configuration(node)+"\ncommit")
            ready(l,2 if node=="r2" else 1,node)
            end=clock()
            return dict(start_ms=1000*(cli-t),ready_ms=1000*(end-t))
        starts=list(pool.map(launch,nodes))
        if count>=3:
            for l in labs:
                ping(l)
        def read(item):
            l,node=item
            gate.wait(timeout=10)
            t=clock()
            assert "protocol=242" in l.cli(node,"show ip fib")
            ms=1000*(clock()-t)
            return dict(ms=ms,rows=len(l.ip(node,"route").splitlines()),**resources(l,node))
        time.sleep(.25)
        values=list(pool.map(read,nodes))
        emit(case="instances",trial=trial,variant=variant,n=count,values=values,starts=starts,
             **{key:sum(row[key] for row in values) for key in values[0] if key!="ms"})
        for l,node in nodes:
            stop_experiment(l,node,variant,trial)
            assert "proto 242" not in l.ip(node,"route")


def config(sizes):
    for n in sizes:
        with sandbox() as lab:
            seed(lab,n)
            lab.start(R)
            ready(lab,n)
            for trial in range(4):
                meta=dict(n=n,trial=trial)
                transaction(lab,meta)
                with connect(lab.file(R,"sock")) as s:
                    call(s,"configure terminal")
                    batch=routes(n,n+100).splitlines()
                    t=clock()
                    for line in batch:
                        call(s,line)
                    emit(case="batch100",**meta,ms=1000*(clock()-t))
                    call(s,"abort")
                if n:
                    for remove in [True,False]:
                        with connect(lab.file(R,"sock")) as s:
                            call(s,"configure terminal")
                            call(s,routes(n-1,n,remove).strip())
                            t=clock()
                            reply,ns=call(s,"commit")
                            version=re.search(r"version=(\d+)",reply["output"])[1]
                            seen={}
                            expected=n-int(remove)
                            while True:
                                state=call(s,"show system status")[0]["output"]
                                now=(clock()-t)*1000
                                assert now<60000, state
                                if "Running version="+version+"\n" in state:
                                    seen.setdefault("running_ms",now)
                                if f"Interface sync=Ready config=Some({version})" in state:
                                    seen.setdefault("interface_ms",now)
                                rib=re.search(r"RIB sync=Ready version=(\d+) config=Some\("+version+r"\)",state)
                                if rib:
                                    seen.setdefault("rib_ms",now)
                                    if f"Forwarding sync=Ready route=Ready rib=Some({rib[1]}) owned={expected} " in state:
                                        seen["fib_ms"]=now
                                        break
                                time.sleep(.0005)
                            check_routes(lab,expected)
                            emit(case="remove" if remove else "add",**meta,commit_ms=ns/1e6,
                                 **seen,**resources(lab),status=state)
            lab.stop(R)


def backlog():
    import signal
    for trial in range(4):
        with sandbox() as lab:
            seed(lab,100)
            lab.ip(R,"link add flood type dummy")
            lab.start(R)
            ready(lab,100)
            wait(lambda: "confirmed_rows=102" in lab.log(R))
            p=lab.children[R]
            before=lab.cli(R,"show system status")
            p.send_signal(signal.SIGSTOP)
            try:
                wait(lambda: Path(f"/proc/{p.pid}/status").read_text().split("State:")[1].strip().startswith("T"))
                sp.run(["ip","-n",lab.ns[R],"-batch","-"],check=True,text=True,
                       input="".join(f"link set flood mtu {1400+i%2}\n" for i in range(4096)))
            finally:
                t=clock()
                p.send_signal(signal.SIGCONT)
            wait(lambda:"mtu=1401" in lab.cli(R,"show interface"),30)
            ready(lab,100)
            end=clock()
            check_routes(lab,100)
            status=lab.cli(R,"show system status")
            assert int(re.search(r"recoveries=(\d+)",status)[1])>int(re.search(r"recoveries=(\d+)",before)[1])
            emit(case="backlog",trial=trial,ms=1000*(end-t),status=status,before=before,**resources(lab))
            lab.stop(R)


def verify_sockets(lab,variant,stage):
    # Both managers own one request socket and one multicast socket.
    usage=resources(lab)
    proc=Path("/proc",str(lab.pid(R)))
    fds={p.readlink().as_posix() for p in (proc/"fd").iterdir()}
    rows=[line.split() for line in (proc/"net/netlink").read_text().splitlines()[1:]]
    sockets=[row for row in rows if row[1]=="0" and f"socket:[{row[-1]}]" in fds]
    assert len(sockets)==4 and sum(int(row[3],16)!=0 for row in sockets)==2,sockets
    emit(case="namespace",variant=variant,stage=stage,ns=proc.joinpath("ns/net").readlink().as_posix(),
         netlink=[(r[-1],r[3]) for r in sockets],**usage)


def namespaces():
    for variant in "ABC":
        select_variant("A")
        with sandbox() as lab:
            seed(lab,100)
            select_variant(variant)
            lab.start(R)
            ready(lab,100)
            check_routes(lab,100)
            verify_sockets(lab,variant,"startup")
            lab.cli(R,EDIT+routes(100,1000)+"commit\nsave")
            ready(lab,1000)
            check_routes(lab,1000)
            time.sleep(.25)
            ready(lab,1000)
            verify_sockets(lab,variant,"after burst")
            stop_experiment(lab,R,variant,1)
            assert "proto 242" not in lab.ip(R,"route")


def main(case,quick):
    sizes=[100] if quick else [0,100,1000,10000]
    if case=="failure":
        failure()
    elif case=="boundary":
        from perf_boundary import run
        limits()
        run()
    elif case=="interface":
        for diagnostic in ([False] if quick else [False,True]):
            select_variant("trace" if diagnostic else "A")
            interfaces([10] if quick else [10,100,1000],3,diagnostic)
    elif case=="backlog":
        backlog()
    elif case=="config":
        config(sizes)
    elif case=="product":
        product(sizes,3)
    elif case=="trace":
        select_variant("trace")
        product(sizes,3,True)
    elif case=="management":
        management(sizes,3)
    elif case=="namespace":
        namespaces()
    elif case=="runtime":
        runtime(100 if quick else 10000,6)
    elif case=="instances":
        for trial in range(4):
            for count in [1,3,6,12]:
                for variant in ("ABC" if trial%2 else "CBA"):
                    instances(count,trial,variant)
    elif case=="outage":
        from perf_traffic import outage
        outage()
    elif case=="traffic":
        from perf_traffic import run
        run(3,quick)
    elif case=="soak":
        for n in [100,10000]:
            soak(n,1800)
    else:
        raise ValueError(case)


if __name__=="__main__":
    main(sys.argv[1],sys.argv[2]=="quick")
