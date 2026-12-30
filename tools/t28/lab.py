"""Use the existing private M2 topology, UDS protocol and normal shutdown."""
import hashlib
import json
import os
from pathlib import Path
import re
import sys
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
from time import perf_counter_ns as now, sleep, monotonic

import nos_lab
from perf_lab import R, sandbox, resources, ready, routes, emit, wait, connect, call
from verify_router import NODES, EDIT, configuration, initial, check, ping
from runtime_lab import configure

DEST = "198.18.0.0/32"
GW = "10.0.12.2"
ALT = "10.0.42.2"


def select(tag):
    nos_lab.ROUTER = Path("target/t28", tag,"nos-router").resolve(strict=True)


def finish(lab, node):
    t = now()
    lab.stop(node)
    ns = now()-t
    assert not lab.ip(node, "route show proto 242")
    assert "runtime_shutdown=complete" in lab.log(node)
    return ns


def query(path, cmd, clients, repetitions):
    gate = Barrier(clients)

    def run(_):
        with connect(path) as s:
            result = []
            for _ in range(repetitions):
                gate.wait(timeout=30)
                r, elapsed = call(s, cmd)
                assert "Static via" in r["output"]
                result.append([r["query_ns"], r["execute_ns"], elapsed])
            return result
    with ThreadPoolExecutor(clients) as pool:
        return sum(pool.map(run, range(clients)), [])


def events(lab, offset):
    return [(k, int(v)) for k,v in re.findall(r"^T28 (\w+) (\d+)", lab.log(R)[offset:], re.M)]


def change(lab, edit, count, gateway):
    path = lab.file(R, "sock")
    offset = len(lab.log(R))
    with connect(path) as s:
        for cmd in (EDIT + edit.strip()).splitlines():
            call(s, cmd)
        start = now()
        reply, commit = call(s, "commit")
        version = re.search(r"version=(\d+)", reply["output"])[1]
        rib = None
        while True:
            status = call(s, "show system status")[0]["output"]
            elapsed = now()-start
            assert elapsed < 90e9, status
            m = re.search(r"RIB sync=Ready version=(\d+) config=Some\((\d+)\)", status)
            if edit.startswith("interface"):
                applied = f"Interface sync=Ready config=Some({version})" in status
                if applied and "link12 Applied" in status:
                    target = "10.0.42.0/30" if "ip address" in edit else "10.0.12.0/30"
                    row = call(s, "show ip route "+target)[0]["output"]
                    applied = ("not found" if count==0 else "Connected") in row
            else:
                applied = m and m[2]==version
            if m and applied:
                rib = rib or elapsed
                if f"Forwarding sync=Ready route=Ready rib=Some({m[1]}) owned={count} " in status:
                    break
            sleep(.0005)
        # A link change can first publish a Ready report for the old interface snapshot.
        def matches():
            rows = lab.ip(R, "route show proto 242")
            return rows.count("via ") == count and (
                f"198.18.0.0 via {gateway} " in rows if gateway else "198.18.0.0 via " not in rows)
        wait(matches, 90)
        confirmed = now()-start
        ready(lab, count)
        for domain in ("route","fib"):
            text=call(s, f"show ip {domain} {DEST}")[0]["output"]
            assert (f"via {gateway} " if gateway else "not found") in text, text
        return dict(commit=commit, rib=rib, fib=elapsed, confirmed=confirmed,
                    version=int(version), events=events(lab, offset))


def canonical(lab):
    result = {}
    for kind in ("route", "fib", "forwarding failures"):
        text = lab.cli(R, "show ip "+kind)
        rows = text.splitlines()
        if kind == "route":
            result["version"] = int(re.search(r"version=(\d+)", rows[0])[1])
        if kind == "fib":
            result["rib_seen"] = int(re.search(r"rib=Some\((\d+)\)", rows[0])[1])
        result[kind] = [re.sub(r"ifindex=\d+", "ifindex=DEV", x) for x in rows[1:]]
    result["kernel"] = sorted(lab.ip(R, "-4 route show table main").splitlines())
    return result


def run(tag, n, trial):
    select(tag)
    configure("2")
    meta = dict(tag=tag, n=n, trial=trial)
    trace = tag.endswith("-trace")
    with sandbox() as lab:
        for node in NODES:
            lab.start(node)
        for node in ("r2","r3"):
            lab.cli(node, configuration(node)+"\ncommit")
        # Exactly n static destinations on r1. Use the original two connected networks.
        lab.cli(R, configuration(R).rsplit("\n",1)[0]+"\n"+routes(0,n)+"commit\nsave")
        ready(lab,n)
        finish(lab, R)
        # Startup milestones are emitted once. Both veth carriers must be ready first.
        for port in ("lan", "link12"):
            wait(lambda: "state UP" in lab.ip(R, "link show dev "+port))
        start = now()
        lab.start(R)
        cli = now()-start
        wait(lambda: "fib_us=" in lab.log(R),90)
        ready(lab,n)
        print("startup",lab.log(R)[-1200:],lab.cli(R,"show system status")[:1100],
              "kernel",lab.ip(R,"route show proto 242").count("via "))
        assert f"confirmed_rows={n+2} " in lab.log(R)
        fields = {k:int(v) for k,v in re.findall(r"\b(\w+_us)=(\d+)",lab.log(R))}
        ready(lab,n)
        emit(case="start", cli=cli, **meta, **fields, **resources(lab))
        path = lab.file(R,"sock")
        for kind in ("route","fib"):
            for suffix in (" "+DEST,""):
                for c in (1,4):
                    offset=len(lab.log(R))
                    cmd="show ip "+kind+suffix
                    samples=query(path, cmd, c, 5 if trace else (32 if suffix else 10))
                    emit(case="cli", cmd=cmd, clients=c, samples=samples, events=events(lab,offset), **meta)
        for op, edit, count, gw in [
            ("delete",routes(0,1,True),n-1,None), ("add",routes(0,1),n,GW),
            ("prepare","interface link12\nip address 10.0.42.1/30",n,GW),
            ("modify",routes(0,1,True)+routes(0,1).replace(GW,ALT),n,ALT),
            ("down","interface link12\nshutdown",0,None),
            ("up","interface link12\nno shutdown",n,ALT)]:
            if op=="prepare":
                lab.cli("r2",EDIT+"interface link21\nip address 10.0.42.2/30\ncommit")
            result=change(lab,edit,count,gw)
            if trace:
                assert "commit" in dict(result["events"])
            emit(case=op, **result, **meta, **resources(lab))
        state=canonical(lab)
        assert len(state["route"])==len(state["fib"])==n+3
        if os.getenv("T28_REFERENCE"):
            print("REFERENCE",json.dumps(state,sort_keys=True))
        emit(case="stop", digest=hashlib.sha256(json.dumps(state,sort_keys=True).encode()).hexdigest(),
             ns=finish(lab,R), **meta)
        for node in ("r2","r3"):
            finish(lab,node)


def compare(tag):
    select(tag)
    configure("current")
    with sandbox() as lab:
        # Serialize peer carrier, local connected paths and the first route.
        # Starting all three asynchronously can publish intermediate RIBs.
        for node in NODES:
            lab.start(node)
        for node in ("r3","r2"):
            lab.cli(node,configuration(node)+"\ncommit")
        wait(lambda:"link21 Applied" in lab.cli("r2","show system status"))
        wait(lambda:"UP" in lab.ip("r2","link show link21").split(">")[0])
        def record(name):
            state=canonical(lab)
            assert state["version"]==state["rib_seen"]
            emit(case="diff",tag=tag,step=name,state=state)
        for count,(port,address) in enumerate([("lan","192.168.1.1/24"),("link12","10.0.12.1/30")],1):
            lab.cli(R,EDIT+f"interface {port}\nno shutdown\nmtu 1500\nip address {address}\ncommit")
            target = "192.168.1.0/24" if port=="lan" else "10.0.12.0/30"
            wait(lambda: "Connected" in lab.cli(R,"show ip fib "+target))
            assert lab.ip(R,"-4 route show table main").count("proto kernel")==count
            ready(lab,0)
            record(port)
        lab.cli(R,EDIT+"ip route 192.168.3.0/24 10.0.12.2\ncommit")
        ready(lab,1)
        ping(lab)
        record("initial")
        for op,cmd,n,gw in [
            ("add",routes(0,1),2,GW),
            ("delete",routes(0,1,True),1,None),
            ("restore",routes(0,1),2,GW),
            ("down","interface link12\nshutdown",0,None),
            ("up","interface link12\nno shutdown",2,GW),
            ("secondary","interface link12\nip address 10.0.42.1/30",2,GW),
            ("modify",routes(0,1,True)+routes(0,1).replace(GW,ALT),2,ALT),
            ("revert",routes(0,1,True).replace(GW,ALT)+routes(0,1),2,GW)]:
            if op=="secondary":
                lab.cli("r2",EDIT+"interface link21\nip address 10.0.42.2/30\ncommit")
            change(lab,cmd,n,gw)
            record(op)
        lab.ip(R,"route add 198.18.0.1/32 dev link12 metric 4242")
        lab.cli(R,EDIT+routes(1,2)+"commit")
        wait(lambda:"198.18.0.1/32 Conflict" in lab.cli(R,"show ip forwarding failures"))
        record("foreign")
        lab.ip(R,"route del 10.0.12.0/30")
        lab.cli(R,EDIT+routes(2,3)+"commit")
        wait(lambda:'198.18.0.2/32 Failed("Kernel(' in lab.cli(R,"show ip forwarding failures"))
        record("failed")
        lab.ip(R,"route add 10.0.12.0/30 dev link12 proto kernel scope link src 10.0.12.1")
        wait(lambda:"protocol=242" in lab.cli(R,"show ip fib 198.18.0.2/32"))
        wait(lambda: "Connected" in lab.cli(R,"show ip fib 10.0.12.0/30"))
        record("recovered")
        if tag.endswith("-changes"):
            for line in lab.log(R).splitlines():
                if line.startswith("OPS "):
                    print(line)
        for node in NODES:
            finish(lab,node)
        assert "metric 4242" in lab.ip(R,"route show 198.18.0.1/32")


def stability(mode, seconds):
    select("B")
    configure(mode)
    with sandbox() as lab:
        initial(lab)
        for i in range(50):
            finish(lab,R)
            lab.start(R)
            check(lab,R)
            emit(case="restart", cycle=i+1,mode=mode)
        t=monotonic()
        i=0
        while monotonic()-t<seconds:
            change(lab,routes(0,1),2,GW)
            change(lab,"interface link12\nshutdown",0,None)
            change(lab,"interface link12\nno shutdown",2,GW)
            change(lab,routes(0,1,True),1,None)
            check(lab,R)
            if i%20==0:
                ping(lab)
                emit(case="sample",mode=mode,seconds=monotonic()-t,cycle=i,**resources(lab))
            i+=1
            sleep(.1)
        duration=monotonic()-t
        ping(lab)
        for node in NODES:
            finish(lab,node)
        emit(case="finish",mode=mode,cycles=i,seconds=duration,live=0)


if __name__ == "__main__":
    if sys.argv[1]=="diff":
        compare(sys.argv[2])
    elif sys.argv[1]=="soak":
        stability(sys.argv[2],int(sys.argv[3]))
    else:
        run(sys.argv[1],int(sys.argv[2]),int(sys.argv[3]))
