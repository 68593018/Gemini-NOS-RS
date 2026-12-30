"""Isolated M2 fixture. Supplement T30 data with independent event timings."""

import json
import subprocess as sp
import sys
from pathlib import Path

import lab as m
import network as t

R = m.R
# RTM_NEWROUTE and RTM_DELROUTE for the fixture's reserved protocol.
MONITOR = """
import socket,struct,time,sys
s=socket.socket(socket.AF_NETLINK,socket.SOCK_RAW,0)
s.bind((0,0x40))
s.settimeout(30)
print("ready",flush=True)
seen=[]
while len(seen)<int(sys.argv[1]):
    data=s.recv(65536)
    stamp=time.monotonic_ns()
    while data:
        length,kind=struct.unpack_from("=IH",data)
        assert length>=16
        if kind in (24,25) and data[21]==242:
            seen.append((kind,stamp))
            if len(seen)<=4: print("monitor",kind,stamp,data[:length].hex(),file=sys.stderr)
        data=data[(length+3)&~3:]
print(len(seen),sum(k==25 for k,_ in seen),seen[0][1],seen[-1][1])
"""


def measure(lab, tag, n, trial, width, case):
    other = "192.168.1.10"
    withdraw = m.routes(0, width, True)
    install = m.routes(0, width)
    edit = {
        "delete": withdraw,
        "add": install,
        "modify": withdraw + install.replace(m.GW, other),
    }[case]
    gw = {"delete": None, "add": m.GW, "modify": other}[case]
    count = n - width if case == "delete" else n
    num = width * (2 if case == "modify" and tag == "A" else 1)
    cmd = lab.execute(R, "python3", "-c", MONITOR, str(num))
    original = m.call

    def timed(sock, line):
        if line == "commit":
            timed.start = m.now()
        return original(sock, line)

    print("before", case, width, lab.cli(R, "show system status"))
    with sp.Popen(cmd, stdout=sp.PIPE, text=True) as proc:
        try:
            assert proc.stdout.readline().strip() == "ready"
            m.call = timed
            result = m.change(lab, edit, count, gw)
            events, deletes, first, last = map(int, proc.stdout.readline().split())
            print(
                "observed",
                events,
                deletes,
                first,
                last,
                lab.cli(R, "show system status"),
            )
            assert events == num and deletes == (
                width if case == "delete" or num > width else 0
            )
            assert proc.wait(timeout=5) == 0
        finally:
            m.call = original
            if proc.poll() is None:
                proc.kill()
    begin = m.now()
    rows = json.loads(lab.ip(R, "-j -4 route show proto 242"))
    elapsed = m.now() - begin
    installed = {r["dst"]: r["gateway"] for r in rows if r["metric"] == 4242}
    assert len(installed) == len(rows) == count
    for i in range(n):
        prefix = f"198.18.{i // 256}.{i % 256}"
        assert installed.get(prefix) == (gw if i < width else m.GW)
    m.emit(
        tag=tag,
        n=n,
        trial=trial,
        width=width,
        case=case,
        notify_first=first - timed.start,
        notify_last=last - timed.start,
        dump=elapsed,
        deletes=deletes,
        writes=events,
        **result,
        **m.resources(lab),
    )
    if case == "modify":
        m.change(lab, withdraw.replace(m.GW, other) + install, n, m.GW)


def batches(tag, n, i):
    m.configure("2")
    with m.sandbox() as lab:
        for node in m.NODES:
            lab.start(node)
        for node in ("r2", "r3"):
            lab.cli(node, m.configuration(node) + "\ncommit")
        lab.cli(
            R,
            m.configuration(R).rsplit("\n", 1)[0]
            + "\n"
            + m.routes(0, n)
            + "commit\nsave",
        )
        m.ready(lab, n)
        # owned counts statics only. The alternate LAN gateway also needs
        # its connected path before a modification can be a single Replace.
        for prefix in ("192.168.1.0/24", "10.0.12.0/30"):
            for table in ("route", "fib"):
                m.wait(
                    lambda prefix=prefix, table=table: (
                        prefix + " Connected" in lab.cli(R, f"show ip {table} {prefix}")
                    ),
                    90,
                )
        m.ready(lab, n)
        for width in (1, 10, 100, 1000):
            for case in ("delete", "add", "modify"):
                measure(lab, tag, n, i, width, case)
        print(lab.cli(R, "show system status"))
        for node in m.NODES:
            m.finish(lab, node)


mode, tag, n, i = sys.argv[1:]
n, i = int(n), int(i)


def select(_):
    folder = {"A": "t29/B", "B": "r2", "B-trace": "r2/trace"}[tag]
    m.nos_lab.ROUTER = Path("target", folder, "nos-router").resolve(strict=True)


t.select = m.select = select
select(tag)
if mode == "cold":
    t.exercise(tag, n, 0, 20)
elif mode == "normal":
    m.run(tag, n, i)
elif mode == "compare":
    m.compare(tag)
else:
    batches(tag, n, i)
