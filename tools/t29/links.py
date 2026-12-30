"""Measure link transitions after the affected RIB and FIB queries return."""

import re
import sys
from network import m, R, select


def transition(lab, up, tag, n, trial):
    expected = n if up else 0
    expected_row = "Static via" if up else "not found"
    edit = "no shutdown" if up else "shutdown"
    with m.connect(lab.file(R, "sock")) as sock:

        def query(cmd):
            return m.call(sock, cmd)[0]["output"]

        for line in (m.EDIT + "interface link12\n" + edit).splitlines():
            query(line)
        start = m.now()
        version = int(re.search(r"version=(\d+)", query("commit"))[1])
        rib = None
        while True:
            assert m.now() - start < 90e9
            if expected_row in query("show ip route " + m.DEST):
                rib = rib or (m.now() - start)
                if expected_row in query("show ip fib " + m.DEST):
                    status = query("show system status")
                    route = re.search(r"RIB sync=Ready version=(\d+)", status)
                    if (
                        route
                        and f"Interface sync=Ready config=Some({version})" in status
                        and f"Forwarding sync=Ready route=Ready rib=Some({route[1]}) owned={expected} "
                        in status
                    ):
                        break
            m.sleep(0.0005)
        fib = m.now() - start
        rows = lab.ip(R, "route show proto 242")
        assert rows.count("via ") == expected
        if up:
            assert "198.18.0.0 via 10.0.42.2 " in rows
        m.emit(
            case="up" if up else "down",
            tag=tag,
            n=n,
            trial=trial,
            rib=rib,
            fib=fib,
            confirmed=m.now() - start,
            version=version,
        )


def run(tag, n, trial):
    select(tag)
    m.configure("2")
    with m.sandbox() as lab:
        for node in m.NODES:
            lab.start(node)
        for node in ("r2", "r3"):
            lab.cli(node, m.configuration(node) + "\ncommit")
        lab.cli(
            R, m.configuration(R).rsplit("\n", 1)[0] + "\n" + m.routes(0, n) + "commit"
        )
        m.ready(lab, n)
        lab.cli("r2", m.EDIT + "interface link21\nip address 10.0.42.2/30\ncommit")
        m.change(lab, "interface link12\nip address 10.0.42.1/30", n, m.GW)
        m.change(
            lab, m.routes(0, 1, True) + m.routes(0, 1).replace(m.GW, m.ALT), n, m.ALT
        )
        transition(lab, False, tag, n, trial)
        transition(lab, True, tag, n, trial)
        for node in m.NODES:
            m.finish(lab, node)


if __name__ == "__main__":
    run(sys.argv[1], int(sys.argv[2]), int(sys.argv[3]))
