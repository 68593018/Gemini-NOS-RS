"""Reproduce same-subnet primary renumbering and inspect actual gateway reachability."""

import lab as m
from pathlib import Path
import sys

m.configure("2")
R = m.R
m.nos_lab.ROUTER = Path(
    "target/t31", sys.argv[1] if len(sys.argv) > 1 else "B", "nos-router"
).resolve(strict=True)
with m.sandbox() as lab:
    m.initial(lab)
    print(lab.ip(R, "route show table main"))
    print(
        lab.cli(
            R,
            m.EDIT
            + "interface link12\nno ip address 10.0.12.1/30\nip address 10.0.12.1/29\ncommit",
        )
    )
    m.wait(lambda: "10.0.12.0/29" in lab.cli(R, "show ip fib"))
    print(lab.ip(R, "route show table main"))
    print(
        lab.cli(
            R,
            m.EDIT
            + "interface link12\nno ip address 10.0.12.1/29\nip address 10.0.12.3/29\ncommit",
        )
    )
    m.wait(lambda: "10.0.12.3/29 Applied" in lab.cli(R, "show interface link12"))
    for delay in [0.1, 1, 5]:
        m.sleep(delay)
        for cmd in [
            "show interface link12",
            "show ip route",
            "show ip fib",
            "show system status",
        ]:
            print(lab.cli(R, cmd))
        rows = lab.ip(R, "route show table main")
        print("KERNEL", delay, rows)
    for node in m.NODES:
        m.finish(lab, node)
    assert "192.168.3.0/24 via 10.0.12.2" in rows
