"""Run via net.sh. Per-event oracle uses CLI and an independent iproute2 dump."""

import ipaddress
import json
import random
import re
import sys
from pathlib import Path

import lab as m

seed = 304242
rng = random.Random(seed)
m.configure("2")
m.nos_lab.ROUTER = Path("target/r2/nos-router").resolve(strict=True)
R = m.R
gateways = {m.GW: "link12", "192.168.1.10": "lan"}
prefixes = ["0.0.0.0/0", "203.0.113.0/24", "100.64.0.0/10"] + [
    f"198.18.0.{i}/32" for i in range(24)
]
state = {"192.168.3.0/24": m.GW}
connected = {"10.0.12.0/30": "link12", "192.168.1.0/24": "lan"}
foreign = prefixes[-1]
replay = (
    [
        json.loads(x[6:])
        for x in Path(sys.argv[1]).read_text().splitlines()
        if x.startswith("EVENT ")
    ]
    if len(sys.argv) > 1
    else None
)


def check(lab, sock, version):
    def command(cmd):
        return m.call(sock, cmd)[0]["output"]

    def settled():
        s = command("show system status")
        rib = re.search(r"RIB sync=Ready version=(\d+) config=Some\((\d+)\)", s)
        return (
            rib
            and rib[2] == version
            and f"Forwarding sync=Ready route=Ready rib=Some({rib[1]}) owned={len(state)} "
            in s
        )

    m.wait(settled)
    expected = {p: ("Static", g, gateways[g]) for p, g in state.items()}
    expected.update({p: ("Connected", "-", d) for p, d in connected.items()})
    evidence = {}
    for table in ("route", "fib"):
        rows = command("show ip " + table).splitlines()[1:]
        actual = {}
        for row in rows:
            key, source, _, gateway, _, dev, *_ = row.split()
            actual[key] = (source, gateway, dev)
            if table == "fib":
                assert row.endswith(
                    "table=254 protocol="
                    + ("242 metric=4242" if source == "Static" else "2 metric=0")
                )
        assert len(rows) == len(expected) and actual == expected, (expected, rows)
        evidence[table] = rows
    kernel = json.loads(lab.ip(R, "-j -4 route show table main"))
    actual = {}
    external = []
    for row in kernel:
        p = (
            "0.0.0.0/0"
            if row["dst"] == "default"
            else str(ipaddress.ip_network(row["dst"]))
        )
        if row.get("metric") == 18:
            external.append((p, row["dev"], str(row["protocol"])))
        elif str(row["protocol"]) == "242":
            assert row["metric"] == 4242
            actual[p] = ("Static", row["gateway"], row["dev"])
        else:
            assert row["protocol"] == "kernel"
            actual[p] = ("Connected", "-", row["dev"])
    assert external == [(foreign, "link12", "77")]
    assert len(kernel) == len(expected) + 1 and actual == expected, (expected, kernel)
    print("CHECK", json.dumps(dict(**evidence, kernel=kernel), sort_keys=True))


with m.sandbox() as lab:
    m.initial(lab)
    lab.ip(R, f"route add {foreign} dev link12 proto 77 metric 18")
    with m.connect(lab.file(R, "sock")) as sock:
        for i in range(1000):
            if replay:
                changes = replay[i]["changes"]
            else:
                changes = []
                for p in rng.sample(prefixes, rng.choice([1, 1, 2, 4, 10])):
                    old = state.get(p)
                    new = rng.choice(
                        [x for x in gateways if x != old] + ([None] if old else [])
                    )
                    changes.append([p, new])
            print("EVENT", json.dumps({"seed": seed, "i": i, "changes": changes}))
            m.call(sock, "configure terminal")
            for p, g in changes:
                if p in state:
                    m.call(sock, f"no ip route {p} {state.pop(p)}")
                if g:
                    m.call(sock, f"ip route {p} {g}")
                    state[p] = g
            reply = m.call(sock, "commit")[0]["output"]
            version = re.search(r"version=(\d+)", reply)[1]
            m.call(sock, "exit")
            check(lab, sock, version)
    print(lab.cli(R, "show system status"))
    for node in m.NODES:
        m.finish(lab, node)
    assert "metric 18" in lab.ip(R, "route show " + foreign)
print("PASS", seed, 1000)
