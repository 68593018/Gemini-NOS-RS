"""Real backup selection, unrelated MTU and same-name reconstruction."""

import re
from pathlib import Path

import lab as m

m.configure("2")
m.nos_lab.ROUTER = Path("target/t31/B/nos-router").resolve(strict=True)
R = m.R
with m.sandbox() as lab:
    m.initial(lab)

    def change(edit):
        print(lab.cli(R, m.EDIT + edit + "\ncommit"))

    def check(gateway):
        def match():
            return all(
                "Static via " + gateway
                in lab.cli(R, "show ip " + t + " 192.168.3.0/24")
                for t in ("route", "fib")
            ) and "via " + gateway + " " in lab.ip(R, "route show proto 242")

        m.wait(match)
        print(lab.cli(R, "show ip fib"), lab.ip(R, "route show proto 242"))

    change("ip route 192.168.3.0/24 192.168.1.10")
    check(m.GW)
    change("interface link12\nshutdown")
    check("192.168.1.10")
    change("interface link12\nno shutdown")
    check(m.GW)
    print("PASS alternate")
    lab.ip(R, "link add dev test31 type dummy")
    change(
        "interface test31\nno shutdown\nip address 203.0.113.1/24\nexit\nip route 198.51.100.0/24 203.0.113.2"
    )
    m.ready(lab, 2)
    previous = lab.ip(R, "-o link show test31").split(":")[0]
    lab.ip(R, "link del test31")
    m.ready(lab, 1)
    assert "198.51.100.0/24" not in lab.cli(R, "show ip fib")
    lab.ip(R, "link add dev test31 type dummy")
    m.ready(lab, 2)
    new = lab.ip(R, "-o link show test31").split(":")[0]
    assert previous != new and f"test31 ifindex={new}" in lab.cli(R, "show ip fib")
    print("PASS recreation", previous, new, lab.cli(R, "show interface test31"))

    def versions():
        s = lab.cli(R, "show system status")
        print(s)
        return (
            re.search(r"RIB sync=Ready version=(\d+)", s)[1],
            re.search(r"Stats \{ writes: (\d+)", s)[1],
        )

    before = versions()
    change("interface test31\nmtu 1410")
    m.wait(lambda: "mtu=1410" in lab.cli(R, "show interface test31"))
    m.sleep(0.2)
    assert versions() == before
    print("PASS unrelated")
    for node in m.NODES:
        m.finish(lab, node)
