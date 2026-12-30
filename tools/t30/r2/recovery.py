"""Force a real multicast overrun only in the disposable lab."""

import os
import signal
import subprocess as sp
from pathlib import Path

import lab as m

m.nos_lab.ROUTER = Path("target/r2/nos-router").resolve(strict=True)
m.configure("current")
R = m.R
with m.sandbox() as lab:
    m.initial(lab)
    lab.ip(R, "route add 192.168.3.0/24 dev lan proto 77 metric 18")
    m.finish(lab, R)
    lab.start(R)
    m.ready(lab, 1)

    def status():
        return lab.cli(R, "show system status")

    def fib():
        return lab.cli(R, "show ip fib")

    def dummy():
        lab.ip(R, "link add t30probe type dummy")

    dummy()
    lab.ip(R, "link set t30probe up")
    lab.ip(R, "addr add 203.0.113.1/24 dev t30probe")
    lab.cli(
        R,
        m.EDIT
        + "interface t30probe\nno shutdown\nip address 203.0.113.1/24\nexit\nip route 198.51.100.0/24 203.0.113.2\ncommit",
    )
    m.ready(lab, 2)
    before = lab.ip(R, "-o link show t30probe").split(":")[0]
    print(status(), fib())
    lab.ip(R, "link del t30probe")
    m.ready(lab, 1)
    assert "198.51.100.0/24" not in fib()
    print(status(), fib())
    dummy()
    lab.ip(R, "link set t30probe up")
    lab.ip(R, "addr add 203.0.113.1/24 dev t30probe")
    m.ready(lab, 2)
    after = lab.ip(R, "-o link show t30probe").split(":")[0]
    assert before != after and f"t30probe ifindex={after}" in fib()
    print(status(), fib())
    pid = lab.pid(R)
    assert pid == lab.children[R].pid
    os.kill(pid, signal.SIGSTOP)
    try:
        script = "".join(
            f"route add 198.19.{i // 256}.{i % 256}/32 dev lan proto 77 metric 18\n"
            for i in range(2048)
        )
        sp.run(lab.execute(R, "ip", "-batch", "-"), input=script, text=True, check=True)
    finally:
        os.kill(pid, signal.SIGCONT)
    m.wait(lambda: "ENOBUFS" in status().split("Forwarding sync=")[1])
    m.ready(lab, 2)
    print(status(), fib(), lab.ip(R, "route show proto 242"))
    assert lab.ip(R, "route show proto 77").count("metric 18") == 2049
    assert lab.ip(R, "route show proto 242").count("via ") == 2
    # The lower metric wins despite a successful NOS ACK.
    lookup = lab.ip(R, "route get 192.168.3.10")
    print("metric 18", lookup)
    assert "dev lan" in lookup
    m.ping(lab, False)
    lab.ip(R, "route add 192.168.3.0/24 dev lan proto 77 metric 5000")
    lab.ip(R, "route del 192.168.3.0/24 dev lan proto 77 metric 18")
    lookup = lab.ip(R, "route get 192.168.3.10")
    print("metric 5000", lookup)
    assert "via 10.0.12.2 dev link12" in lookup
    m.ping(lab)
    for node in m.NODES:
        m.finish(lab, node)
    assert lab.ip(R, "route show proto 77").count("metric 18") == 2048
    assert "metric 5000" in lab.ip(R, "route show proto 77")
    print("PASS cold coexistence, delete/recreate, ENOBUFS, external preserved")
