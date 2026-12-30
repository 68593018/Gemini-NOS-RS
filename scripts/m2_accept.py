"""Supplement verify-router functional with post-restart UDP and gateway changes."""
import json
from contextlib import contextmanager
import traceback
import subprocess as sp
from nos_env import HOSTS, NODES
from perf_lab import sandbox, wait
from runtime_lab import configure
from verify_router import DEST, EDIT, ROUTE, initial, traffic

UDP = """
import socket, sys
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.settimeout(8)
payload = bytes(range(256)) * 4
if len(sys.argv) == 2:
    s.bind(('', 0))
    print(s.getsockname()[1], flush=True)
    data, peer = s.recvfrom(2048)
    assert peer[0] == sys.argv[1] and data == payload
    s.sendto(payload[::-1], peer)
else:
    s.connect((sys.argv[1], int(sys.argv[2])))
    s.send(payload)
    assert s.recv(2048) == payload[::-1]
"""


def udp(lab):
    for src, dst in ("ab", "ba"):
        with sp.Popen(lab.execute(dst, "python3", "-c", UDP, HOSTS[src]),
                      stdout=sp.PIPE, text=True) as server:
            port = server.stdout.readline().strip()
            assert port.isdigit()
            sp.check_call(lab.execute(src, "python3", "-c", UDP, HOSTS[dst], port), timeout=10)
            assert server.wait(timeout=10) == 0
            print("UDP verified", src, dst, "1024 bytes each way")


def path(lab, gateway):
    def synced():
        outputs = [lab.cli("r1", f"show ip {name} {DEST}") for name in ("route", "fib")]
        rows = json.loads(lab.ip("r1", "-j route show "+DEST))
        if gateway:
            ok = (all(f"{DEST} Static via {gateway} dev link12 " in out for out in outputs)
                  and len(rows) == 1 and rows[0].get("gateway") == gateway
                  and rows[0]["dev"] == "link12" and str(rows[0]["protocol"]) == "242"
                  and rows[0]["metric"] == 4242)
        else:
            ok = not rows and all("not found" in out for out in outputs)
        if ok:
            print("path", outputs, rows)
        return ok
    wait(synced)


@contextmanager
def diagnostics(lab):
    try:
        yield
    except Exception:
        traceback.print_exc()
        print("::error::" + traceback.format_exc().replace("%","%25").replace("\n","%0A"))
        for node in NODES:
            print("Failure diagnostics", node, lab.ns[node])
            for cmd in ("-details link", "-4 addr", "-4 route show table all", "neigh"):
                try:
                    print(node, cmd, lab.ip(node, cmd))
                except Exception as error:
                    print(error)
            for cmd in ("show system status", "show running-config", "show interface status",
                        "show ip route", "show ip fib", "show ip forwarding failures"):
                try:
                    if lab.pid(node):
                        print(node, cmd, lab.cli(node, cmd))
                except Exception as error:
                    print(error)
            try:
                print(node, lab.log(node))
            except Exception as error:
                print(error)
        raise


def exercise(mode):
    configure(mode)
    with sandbox() as lab, diagnostics(lab):
        initial(lab)
        udp(lab)
        path(lab, "10.0.12.2")
        # Both transit addresses and the replacement next hop go through NOS.
        for node, port, host in (("r2", "link21", 2), ("r1", "link12", 1)):
            print(lab.cli(node, EDIT+f"interface {port}\nip address 10.0.42.{host}/30\nexit\ncommit"))
            wait(lambda: "Connected" in lab.cli(node, "show ip fib 10.0.42.0/30"))
        other = f"ip route {DEST} 10.0.42.2"
        print(lab.cli("r1", EDIT+"no "+ROUTE+"\n"+other+"\ncommit"))
        path(lab, "10.0.42.2")
        traffic(lab)
        udp(lab)
        saved = {}
        for node in NODES:
            print(lab.cli(node, "save"))
            saved[node] = lab.cli(node, "show running-config")
        assert ROUTE not in saved["r1"] and other in saved["r1"]
        print(lab.cli("r1", EDIT+"no "+other+"\ncommit"))
        path(lab, None)
        for node in NODES:
            lab.stop(node)
            assert not lab.ip(node, "route show proto 242")
        for node in NODES:
            lab.start(node)
            assert saved[node] == lab.cli(node, "show running-config")
        path(lab, "10.0.42.2")
        traffic(lab)
        udp(lab)
        # Foreign conflict fixture only. No host traffic uses this prefix.
        target = "198.51.100.0/24"
        lab.ip("r1", f"route add {target} dev link12 metric 4242")
        foreign = lab.ip("r1", "route show "+target)
        assert "metric 4242" in foreign
        lab.cli("r1", EDIT+f"ip route {target} 10.0.12.2\ncommit")
        wait(lambda: target+" Conflict" in lab.cli("r1", "show ip forwarding failures"))
        assert "not found" in lab.cli("r1", "show ip fib "+target)
        print("foreign", foreign, lab.cli("r1", "show ip forwarding failures"))
        for node in NODES:
            lab.stop(node)
            print(node, lab.log(node))
            assert not lab.ip(node, "route show proto 242")
            assert "runtime_shutdown=complete" in lab.log(node)
        assert lab.ip("r1", "route show "+target) == foreign
        print("foreign retained", foreign)
    print("PASS M2", mode)


if __name__ == "__main__":
    for runtime in ("current", "2"):
        exercise(runtime)
