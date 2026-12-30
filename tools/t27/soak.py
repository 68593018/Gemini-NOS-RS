"""RS-T27 mixed production CLI and kernel lifecycle check, one private lab per runtime."""
import os
import re
import subprocess as sp
import sys
from time import monotonic, sleep
from runtime_lab import configure
from perf_lab import sandbox, seed, ready, resources, routes, emit, wait, R
from perf_uds import connect, call, frame, receive

mode, seconds = sys.argv[1:]
configure(mode)
seconds = int(seconds)


def version(text):
    return int(re.search(r"version=(\d+)", text)[1])


def run(lab):
    path = lab.file(R, "sock")
    seed(lab, 3)
    lab.start(R)
    ready(lab,3)
    key = routes(9,10).strip()
    def output(cmd):
        with connect(path) as s:
            return call(s,cmd)[0]["output"]
    def check_file():
        saved = version(output("save"))
        cold = sp.check_output(["target/release/nos-startup-convert","check",lab.file(R,"bin")], text=True)
        assert version(cold)==saved and cold.strip()==output("show running-config").strip()
    def edit(s, mtu):
        for cmd in ("configure terminal","interface lan",f"mtu {mtu}","exit",key):
            call(s,cmd)
    def commit(s):
        return version(call(s,"commit")[0]["output"])
    def applied(mtu,present):
        return (f"mtu {mtu} " in lab.ip(R,"link show lan") and
                ("via 10.0.12.2" in lab.ip(R,"route show 198.18.0.9/32"))==present)
    # More keys than the route cursor holds, forcing a full refresh.
    batch=routes(100,400)
    lab.cli(R,"configure terminal\n"+batch+"commit")
    ready(lab,303)
    output("rollback")
    ready(lab,3)
    # Absent device, then appearance without another commit.
    lab.cli(R,"configure terminal\ninterface late27\nmtu 1399\ncommit")
    wait(lambda: "Failed" in output("show interface late27"))
    lab.ip(R,"link add late27 type dummy")
    wait(lambda: "mtu 1399 " in lab.ip(R,"link show late27"))
    output("rollback")
    lab.ip(R,"link del late27")
    print("PASS overflow failed-apply recovery")
    v=version(output("show running-config"))
    check_file()
    start=monotonic()
    samples=[]
    next_sample=0
    cycles=0
    while monotonic()-start<seconds:
        with connect(path) as a, connect(path) as b:
            edit(a,1490)
            edit(b,1480)
            assert commit(a)==v+1
            b.sendall(frame("commit"))
            assert "Conflict" in receive(b)["error"]
            assert "mtu 1480" in call(b,"show candidate-config")[0]["output"]
            call(b,"abort")
            wait(lambda: applied(1490,True))
            if cycles%10==0:
                check_file()
            call(a,"interface lan")
            call(a,"mtu 1491")
            assert commit(a)==v+2
            assert version(output(f"rollback to {v}"))==v+3
        wait(lambda: applied(1500,False))
        v+=3
        cycles+=1
        current=output("show running-config")
        assert version(current)==v and key not in current and "interface lan mtu 1500" in current
        history=output("show configuration history")
        records,keys=map(int,re.search(r"records=(\d+) keys=(\d+)",history).groups())
        assert records<=128 and keys<=10000
        if monotonic()-start>=next_sample:
            check_file()
            usage=resources(lab)
            samples.append(usage)
            emit(case="sample", mode=mode, elapsed=monotonic()-start, cycles=cycles,
                 version=v,records=records,keys=keys,**usage)
            next_sample+=30
        sleep(.04)
    check_file()
    ready(lab,3)
    lab.stop(R)
    log=lab.log(R)
    print(log[-800:])
    assert "remaining_tasks=0" in log and "runtime_shutdown=complete" in log
    if len(samples)>6:
        for field,limit in (("Rss",8192),("Pss",8192),("threads",2),("fd",3)):
            values=[row[field] for row in samples[2:]]
            assert max(values)-min(values)<=limit,(field,values)
    emit(case="finish",mode=mode,cycles=cycles,elapsed=monotonic()-start,version=v,live=0)


with sandbox() as lab:
    run(lab)
