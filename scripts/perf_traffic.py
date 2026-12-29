"""Kernel forwarding in disposable veth topologies. Requires iperf3."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import os
import platform
import re
import shutil
import subprocess as sp
import time

from perf_lab import (R, NODES, EDIT, background, emit, initial, ping, ready,
                      resources, routes, sandbox, wait)


def topology(lab, top):
    if top==3:
        initial(lab)
        return list(NODES)
    lab.ip("b","link del eth0")
    if top==1:
        lab.ip("a","link del eth0")
        lab.ip("a",f"link add eth0 type veth peer name eth0 netns {lab.ns['b']}")
        lab.ip("a","link set eth0 up")
        lab.ip("a","addr add 192.168.3.11/24 dev eth0")
    else:
        lab.ip(R,f"link add wan type veth peer name eth0 netns {lab.ns['b']}")
    lab.ip("b","link set eth0 up")
    lab.ip("b","addr add 192.168.3.10/24 dev eth0")
    if top==1:
        return []
    lab.ip("b","route add default via 192.168.3.1")
    lab.start(R)
    lab.cli(R,EDIT+"interface lan\nno shutdown\nip address 192.168.1.1/24\nexit\n"
            "interface wan\nno shutdown\nip address 192.168.3.1/24\nexit\n"
            "ip route 203.0.113.0/24 192.168.3.10\ncommit")
    ready(lab,1)
    ping(lab)
    return [R]


def control(lab,top,mode):
    if mode=="edit":
        for mtu in (1450,1500):
            lab.cli(R,EDIT+f"interface link12\nmtu {mtu}\nexit\ncommit" if top==2 else
                    EDIT+f"interface unused0\nmtu {mtu}\nexit\ncommit")
            wait(lambda: f"mtu={mtu}" in lab.cli(R,"show interface "+("link12" if top==2 else "unused0")))
    elif mode=="batch":
        for remove in (False,True):
            batch=routes(0,500,remove)
            if top==2:
                batch=batch.replace("10.0.12.2","192.168.3.10")
            lab.cli(R,EDIT+batch+"commit")
            ready(lab,1 if remove else 501)


def cpu():
    ticks=list(map(int,Path("/proc/stat").read_text().splitlines()[0].split()[1:9]))
    return [sum(ticks[i] for i in indices)/os.sysconf("SC_CLK_TCK")
            for indices in [(0,1,2,5,6),(2,5,6)]]


def run(rounds,smoke=False):
    iperf=[shutil.which("iperf3")]
    if not iperf[0]:
        root=Path("target/iperf/usr").resolve()
        iperf=["env","LD_LIBRARY_PATH="+str(root/"lib"/(platform.machine()+"-linux-gnu")),str(root/"bin/iperf3")]
    sp.check_call(iperf+["--version"])
    for top in [1,2,3]:
        with sandbox() as lab, ThreadPoolExecutor(1) as pool:
            routers=topology(lab,top)
            if top==3:
                lab.ip(R,"link add unused0 type dummy")
            with sp.Popen(lab.execute("b",*iperf,"-s"),stdout=sp.DEVNULL) as server:
                try:
                    time.sleep(.2)
                    assert server.poll() is None
                    for trial in range(rounds+1):
                        for mode in (["idle"] if top==1 or smoke else ["idle","cli","edit","batch"]):
                            for name,flags in [("tcp",[]),("parallel",["-P","4"]),("bidir",["--bidir"]),
                                               ("udp100",["-u","-b","100M"]),("udp500",["-u","-b","500M"])]:
                                if smoke and name not in ("tcp","udp100"):
                                    continue
                                with background(lab,2 if mode=="cli" else 0) as reads:
                                    usage=lambda:sum(resources(lab,node)["cpu_s"] for node in routers)
                                    before=usage()
                                    host=cpu()
                                    with sp.Popen(lab.execute("a",*iperf,"-c","192.168.3.10","-J","-t","1",*flags),
                                                  stdout=sp.PIPE,text=True) as client:
                                        try:
                                            time.sleep(.15)
                                            job=pool.submit(control,lab,top,mode)
                                            pingout=sp.check_output(lab.execute("a","ping","-c","10","-i",".04","-W","1",
                                                                               "192.168.3.10"),text=True)
                                            data=json.loads(client.communicate(timeout=10)[0])
                                            assert client.returncode==0 and "error" not in data,data.get("error")
                                            job.result()
                                        finally:
                                            if client.poll() is None:
                                                client.kill()
                                    total,kernel=[a-b for a,b in zip(cpu(),host)]
                                    used=usage()-before
                                end=data["end"]
                                rx=end["sum_received"]
                                assert rx["bytes"]>0
                                reverse=end.get("sum_received_bidir_reverse",{})
                                if name=="bidir":
                                    assert reverse["bytes"]>0
                                rtt=[float(x) for x in re.findall(r"time=([\d.]+)",pingout)]
                                assert len(rtt)==10,pingout
                                emit(case=name,mode=mode,top=top,trial=trial,reads=reads,
                                     mbps=rx["bits_per_second"]/1e6,reverse_mbps=reverse.get("bits_per_second",0)/1e6,
                                     loss_pct=rx.get("lost_percent"),rtt=rtt,total_s=total,kernel_s=kernel,
                                     router_s=used,cpu_per_gb=total*1e9/(rx["bytes"]+reverse.get("bytes",0)),end=end)
                finally:
                    server.terminate()
            for node in routers:
                lab.stop(node)


def outage():
    """Explicit business-path withdrawal, never part of an iperf interval."""
    from verify_router import ROUTE, DEST
    import tempfile
    with sandbox() as lab:
        initial(lab)
        for trial in range(4):
            args=lab.execute("a","ping","-D","-i","0.01","-c","100","-W","0.3","192.168.3.10")
            with tempfile.TemporaryFile(mode="w+") as log, sp.Popen(args,stdout=log) as proc:
                time.sleep(.35)
                withdraw=time.time()
                lab.cli(R,EDIT+"no "+ROUTE+"\ncommit")
                wait(lambda:"not found" in lab.cli(R,"show ip fib "+DEST))
                assert "proto 242" not in lab.ip(R,"route")
                time.sleep(.20)
                restore=time.time()
                lab.cli(R,"rollback")
                ready(lab,1)
                assert proc.wait(timeout=4)==0
                log.seek(0)
                text=log.read()
                print(text)
            replies=[(float(t),int(i)) for t,i in re.findall(
                r"\[([\d.]+)\] \d+ bytes from .*?icmp_seq=(\d+)",text)]
            left=max(pair for pair in replies if pair[0]<restore)
            right=min(pair for pair in replies if pair[0]>=restore)
            assert right[1]>left[1]+1 and restore-left[0]>.1
            emit(case="outage",trial=trial,withdraw=withdraw,restore=restore,replies=replies,
                 gap_ms=1000*(right[0]-left[0]),missing=right[1]-left[1]-1,
                 recovery_ms=1000*(right[0]-restore))
        for node in NODES:
            lab.stop(node)
