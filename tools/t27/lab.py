"""Identical before/after production UDS workload in the M2 lab."""
import os
from pathlib import Path
import nos_lab
import re
import time
from concurrent.futures import ThreadPoolExecutor
from runtime_lab import configure
from perf_lab import sandbox, seed, start, resources, emit, routes, ready, R
from perf_uds import connect, call

now = time.perf_counter_ns
if "TRACE27" in os.environ:
    nos_lab.ROUTER=Path(os.environ["TRACE27"]).resolve()


def trace(lab,meta,operation,offset):
    if "TRACE27" not in os.environ:
        return
    stamps=re.findall(r"^T27 (\w+) (\d+)",lab.log(R)[offset:],re.M)
    assert stamps,(operation,meta)
    emit(case="trace_"+operation,**meta,events=stamps)



def query(path):
    with connect(path) as client:
        return call(client, "show ip route 198.18.0.0/32")[1]


def measure(lab, meta):
    path = lab.file(R, "sock")
    n = meta["n"]
    with ThreadPoolExecutor(4) as pool:
        emit(case="query4", **meta, ns=list(pool.map(query, [path]*4)))
    with connect(path) as s:
        for remove in (True, False):
            _, begin = call(s, "configure terminal")
            reply, edit = call(s, routes(n-1, n, remove).strip())
            offset=len(lab.log(R)) if "TRACE27" in os.environ else 0
            t = now()
            result, commit = call(s, "commit")
            version = re.search(r"version=(\d+)", result["output"])[1]
            rib = None
            while True:
                status = call(s, "show system status")[0]["output"]
                elapsed = now()-t
                assert elapsed < 90e9, status
                m = re.search(r"RIB sync=Ready version=(\d+) config=Some\("+version+r"\)", status)
                if m:
                    rib = rib or elapsed
                    if f"Forwarding sync=Ready route=Ready rib=Some({m[1]}) owned={n-int(remove)} " in status:
                        break
                time.sleep(.0005)
            assert lab.ip(R, "route show proto 242").count("via 10.0.12.2") == n-int(remove)
            emit(case="delete" if remove else "insert", **meta, begin=begin, edit=edit,
                 edit_server=reply["execute_ns"], commit=commit, commit_server=result["execute_ns"],
                 rib=rib, fib=elapsed, confirmed=now()-t, **resources(lab))
            trace(lab,meta,"delete" if remove else "insert",offset)
            call(s, "abort")
        call(s, "configure terminal")
        call(s, "interface lan")
        mtu = 1499 if meta["trial"] % 2 == 0 else 1500
        _, edit = call(s, f"mtu {mtu}")
        offset=len(lab.log(R)) if "TRACE27" in os.environ else 0
        t = now()
        result, commit = call(s, "commit")
        while f"mtu {mtu} " not in lab.ip(R, "link show lan"):
            assert now()-t < 30e9
        emit(case="interface", **meta, edit=edit, commit=commit,
             commit_server=result["execute_ns"], confirmed=now()-t, **resources(lab))
        trace(lab,meta,"interface",offset)
        call(s, "save")
    ready(lab,n)


for mode in ("current", "2"):
    configure(mode)
    for n in (1000, 10000):
        with sandbox() as lab:
            seed(lab,n)
            for trial in range(4):
                meta = dict(n=n, trial=trial, variant=mode)
                start(lab,n,meta,.1)
                measure(lab,meta)
                lab.stop(R)
