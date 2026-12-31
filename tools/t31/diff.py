"""Independent per-batch oracle in the existing M2 lab. Pass a previous log to replay."""

import ipaddress
import json
import random
import re
import sys
from pathlib import Path

import lab as m

seed = 314242
rng = random.Random(seed)
R = m.R
m.configure("2")
m.nos_lab.ROUTER = Path("target/t31/B/nos-router").resolve(strict=True)
replay = None
if len(sys.argv) > 1:
    replay = [
        json.loads(s[6:])
        for s in Path(sys.argv[1]).read_text().splitlines()
        if s.startswith("EVENT ")
    ]
    assert len(replay) == 500
ports = {"link12": [True, 1500, "10.0.12.1/30"], "lan": [True, 1500, "192.168.1.1/24"]}
choices = {
    "link12": ["10.0.12.1/30", "10.0.12.1/29", "10.0.42.1/30", None],
    "lan": ["192.168.1.1/24", "192.168.1.1/25", "192.168.5.1/24", None],
}


def generate():
    name = rng.choice(list(ports))
    up, mtu, ip = ports[name]
    mode = rng.randrange(4)
    if mode == 0:
        up = not up
    elif mode == 1:
        mtu = 1400 + (mtu + 1 + rng.randrange(99)) % 100
    else:
        ip = rng.choice([x for x in choices[name] if x != ip])
    return name, up, mtu, ip


def verify(lab, query, version):
    config = query("show running-config").splitlines()
    assert config[0] == f"Running version={version}"
    routes = {}
    for name, (up, mtu, ip) in ports.items():
        base = f"interface {name}"
        lines = [
            base,
            base + (" no shutdown" if up else " shutdown"),
            base + f" mtu {mtu}",
        ]
        if ip:
            lines.append(base + " ip address " + ip)
        assert [s for s in config if s.startswith(base)] == lines, config
        if up and ip:
            routes[str(ipaddress.ip_interface(ip).network)] = ("Connected", "-", name)
            if name == "link12" and ip.startswith("10.0.12."):
                routes["192.168.3.0/24"] = ("Static", m.GW, name)

    def ready():
        status = query("show system status")
        rib = re.search(r"RIB sync=Ready version=(\d+)", status)
        return (
            rib
            and f"Interface sync=Ready config=Some({version})" in status
            and all(name + " Applied" in status for name in ports)
            and f"route=Ready rib=Some({rib[1]}) " in status
            and all(
                len(query("show ip " + t).splitlines()) == len(routes) + 1
                for t in ("route", "fib")
            )
        )

    m.wait(ready)
    kernel = json.loads(lab.ip(R, "-j address show"))
    public = query("show interface")
    for name, (up, mtu, ip) in ports.items():
        link = next(x for x in kernel if x["ifname"] == name)
        assert ("UP" in link["flags"]) == up and link["mtu"] == mtu
        addresses = [
            x["local"] + "/" + str(x["prefixlen"])
            for x in link["addr_info"]
            if x["family"] == "inet"
        ]
        assert addresses == ([ip] if ip else [])
        assert (
            f"{name} ifindex={link['ifindex']} admin={'Up' if up else 'Down'} oper={link['operstate'].title()} mtu={mtu} "
            in public
        ), public
        assert "ipv4=" + (ip or "") + " Applied" in next(
            x for x in public.splitlines() if x.startswith(name + " ")
        )
    evidence = [config, kernel, public]
    for t in ("route", "fib"):
        rows = query("show ip " + t).splitlines()[1:]
        actual = {}
        for row in rows:
            p, source, _, gw, _, dev, *_ = row.split()
            actual[p] = (source, gw, dev)
        assert actual == routes, (actual, routes)
        evidence.append(rows)
    table = []

    def converged():
        nonlocal table
        table = json.loads(lab.ip(R, "-j -4 route show table main"))
        if (
            len(table) == len(routes)
            and {
                x["dst"]: (
                    "Static" if str(x["protocol"]) == "242" else "Connected",
                    x.get("gateway", "-"),
                    x["dev"],
                )
                for x in table
            }
            == routes
        ):
            return ready()
        print("TRANSIENT", table, query("show system status"))
        m.sleep(0.1)
        return False

    m.wait(converged, 5)
    local = json.loads(lab.ip(R, "-j -4 route show table local"))
    assert {x["dst"] for x in local if x["type"] == "local"} == {
        ip.split("/")[0] for up, _, ip in ports.values() if ip
    }, local
    print("CHECK", json.dumps(evidence + [table, local]))


with m.sandbox() as lab:
    m.initial(lab)
    print("SEED", seed)
    with m.connect(lab.file(R, "sock")) as sock:

        def query(line):
            return m.call(sock, line)[0]["output"]

        query("configure terminal")
        for i in range(500):
            name, up, mtu, ip = replay[i] if replay else generate()
            print("EVENT", json.dumps([name, up, mtu, ip]))
            old = ports[name][2]
            ports[name] = [up, mtu, ip]
            query("interface " + name)
            query("no shutdown" if up else "shutdown")
            query(f"mtu {mtu}")
            if old != ip:
                if old:
                    query("no ip address " + old)
                if ip:
                    query("ip address " + ip)
            v = re.search(r"version=(\d+)", query("commit"))[1]
            verify(lab, query, v)
    for node in m.NODES:
        m.finish(lab, node)
    print("PASS", seed, 500)
