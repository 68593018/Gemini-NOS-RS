"""Disposable five-namespace RS-T12 fixture. All router configuration is in Rust."""
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time
import uuid

mode, binary = sys.argv[1:]
assert mode in ("functional", "stress", "scale", "extended")
tag = "t12-" + uuid.uuid4().hex
ns = {n: tag+n for n in ("a", "r1", "r2", "r3", "b")}
procs = {}
clock = time.monotonic


def ip(node, args):
    return sp.check_output(["ip", "-n", ns[node], *args.split()], text=True).strip()


def execute(node, *args):
    return ["ip", "netns", "exec", ns[node], *args]


def cmd(node="r1", action="check", count=3):
    tmp = Path(node+".tmp")
    tmp.write_text(f"{action} {count}")
    tmp.rename(node+".cmd")
    if action == "stop":
        assert procs[node].wait(timeout=30) == 0
        return
    ok = Path(node+".ok")
    end = clock()+95
    while not ok.exists():
        assert procs[node].poll() is None and clock() < end, (node, action, ip(node, "route"))
        time.sleep(.002)
    ok.unlink()


hosts = {"a": "192.168.1.10", "b": "192.168.3.10"}


def ping(ok=True):
    for src, dst in ("ab", "ba"):
        result = sp.run(execute(src, "ping", "-c1", "-W", "0.3", hosts[dst]), stdout=sp.DEVNULL)
        assert result.returncode == (0 if ok else 1), (src, ok)
        print("ping", src, dst, "reachable", ok)


def tcp(src, dst):
    pre = "import socket;s=socket.socket();s.settimeout(5);data=bytes(range(256))*256;"
    server = pre + "s.bind(('',0));s.listen();print(s.getsockname()[1],flush=True);c,_=s.accept();c.settimeout(5);assert c.makefile('rb').read()==data;c.sendall(b'ok')"
    with sp.Popen(execute(dst, "python3", "-c", server), stdout=sp.PIPE, text=True) as p:
        port = int(p.stdout.readline())
        client = pre + f"s.connect(('{hosts[dst]}',{port}));s.sendall(data);s.shutdown(1);assert s.makefile('rb').read()==b'ok'"
        sp.check_call(execute(src, "python3", "-c", client))
        assert p.wait(timeout=6) == 0
    print("TCP verified 65536 bytes", src, dst)


def topology():
    for name in ns.values():
        sp.check_call(["ip", "netns", "add", name])
    for x, a, y, b in [("a","eth0","r1","lan"), ("r1","link12","r2","link21"),
                       ("r2","link23","r3","link32"), ("r3","lan","b","eth0")]:
        ip(x, f"link add {a} type veth peer name {b} netns {ns[y]}")
    for node, addr in hosts.items():
        ip(node, "link set eth0 up")
        ip(node, f"addr add {addr}/24 dev eth0")
        ip(node, f"route add default via {addr[:-1]}")
    for node in ("r1", "r2", "r3"):
        target = sp.check_output(execute(node, "readlink", "/proc/self/ns/net"), text=True).strip()
        assert target != os.readlink("/proc/self/ns/net")
        procs[node] = sp.Popen(execute(node, "env", "TEST_NETNS="+target, binary, node))
    for node, count in [("r1",3), ("r2",4), ("r3",3)]:
        cmd(node, "check", count)
        print(node, ip(node, "-4 addr"), ip(node, "-4 route"))
    ping()
    tcp("a","b")
    tcp("b","a")


def cycle(i):
    node, dev = ("r1", "link12") if i % 2 == 0 else ("r3", "link32")
    for state in ("down", "up"):
        start = clock()
        cmd(node, "cut" if state == "down" else "heal", 1 if state == "down" else 3)
        cmd("r2", state, 2 if state == "down" else 4)
        control = clock()
        ping(state == "up")
        print(dev, state, "control_ms", (control-start)*1000, "probe_ms", (clock()-start)*1000)
    cmd(action="delete", count=2)
    ping(False)
    cmd(action="rollback")
    ping()
    cmd(action="change")
    assert "via 192.168.1.10" in ip("r1","route show 192.168.3.0/24")
    cmd(action="candidate")
    assert "via 10.0.12.2" in ip("r1","route show 192.168.3.0/24")
    cmd(action="rollback")
    cmd(action="burst")
    cmd(action="slow")
    ip("r1", "route del 192.168.3.0/24 proto 242")
    end = clock()+8
    while "via 10.0.12.2" not in ip("r1", "route show 192.168.3.0/24"):
        assert clock() < end
        time.sleep(.01)
    cmd()
    ip("r1", "route replace 192.168.3.0/24 via 192.168.1.10 proto 77 metric 4242")
    cmd(action="conflict")
    before = ip("r1","route show 192.168.3.0/24")
    assert "proto 77" in before
    cmd(action="restart")
    cmd(action="conflict")
    assert before == ip("r1","route show 192.168.3.0/24")
    ip("r1","route del 192.168.3.0/24 proto 77")
    cmd()
    cmd(action="special", count=5)
    assert "via 10.0.12.2" in ip("r1", "route show default")
    assert "via 10.0.12.2" in ip("r1", "route show 203.0.113.1/32")
    cmd(action="rollback")
    ping()
    print("cycle", i, "PASS")


def main():
    if mode == "stress":
        os.environ["QUIET"] = "1"
    topology()
    if mode == "functional":
        cmd(action="route-restart")
        ping()
    start = clock()
    if mode == "extended":
        for n in (50000,100000):
            for trial in range(4):
                cmd(action="delete",count=2)
                for action,count in [("scale",n+2),("single",n+2),("delete",2)]:
                    t=clock()
                    cmd(action=action,count=count)
                    print("DATA",json.dumps(dict(case=action,n=n,trial=trial,ms=(clock()-t)*1000)))
                cmd(action="rollback")
    elif mode == "scale":
        for n in [100, 1000, 10000]:
            cmd(action="delete", count=2)
            cmd(action="scale", count=n+2)
            cmd(action="single", count=n+2)
            cmd(action="delete", count=2)
            cmd(action="rollback")
    else:
        i = 0
        while i < 2 or (mode == "stress" and clock()-start < 300):
            cycle(i)
            i += 1
    print(mode, "elapsed", clock()-start)
    for node in procs:
        cmd(node,"stop")
        routes = ip(node, "route")
        print(node, "after stop", routes)
        assert all("proto kernel" in row for row in routes.splitlines())


with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    print(tag)
    try:
        main()
    finally:
        for p in procs.values():
            if p.poll() is None:
                p.kill()
                p.wait()
        for name in ns.values():
            if Path("/run/netns", name).exists():
                sp.check_call(["ip","netns","del",name])
        assert tag not in sp.check_output(["ip","netns","list"],text=True)
        print("removed",tag)
print("PASS",mode)
