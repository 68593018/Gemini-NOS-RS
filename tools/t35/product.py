"""Use T28 change and T33 stream against the same versioned M2 fixture."""

import ipaddress
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, "tools/t33")
import perf as stream
from perf import R, m
from runtime_lab import workers

root = Path("target/t35").resolve()
stream.root = root
m.nos_lab.CLIENT = root / "B/nos-cli"
base = m.configuration(R).rsplit("\n", 1)[0] + "\n"


def stats(lab):
    r = m.resources(lab)
    status = Path("/proc", str(lab.pid(R)), "status").read_text()
    r["hwm"] = int(re.search(r"VmHWM:\s+(\d+)", status)[1])
    return r


def measure(lab, meta, kind, fn):
    before = stats(lab)
    first = workers(lab)
    start = m.now()
    result = fn()
    span = m.now() - start
    last = workers(lab)
    after = stats(lab)
    m.emit(
        **meta,
        kind=kind,
        wall=span,
        cpu=100 * (after["scheduled_ns"] - before["scheduled_ns"]) / span,
        switches=after["switches"] - before["switches"],
        wait=after["wait_ns"] - before["wait_ns"],
        worker_ns=[last[t]["ns"] - v["ns"] for t, v in first.items() if t in last],
        before=before,
        after=after,
        **(result or {}),
    )


def verify(lab, n, alt=0, skip=0):
    rows = lab.ip(R, "route show proto 242")
    found = {k: v for k, v in re.findall(r"^(\S+) via (\S+)", rows, re.M)}
    assert len(found) == n - skip, (len(found), n, skip)
    for i in range(skip, n):
        assert found[str(ipaddress.IPv4Address(0xC6120000 + i))] == (
            m.ALT if i < alt else m.GW
        ), i


def update(lab, meta, kind, edit, count, gw):
    def operation():
        t = m.now()
        row = m.change(lab, edit, count, gw)
        row["edit_check"] = m.now() - t
        row["status"] = lab.cli(R, "show system status")
        return row

    measure(lab, meta, kind, operation)


def transition(lab, meta, carrier, up):
    n = meta["n"]
    count = n if up else 0
    kind = ("link" if carrier else "admin") + ("-up" if up else "-down")
    with m.connect(lab.file(R, "sock")) as sock:

        def ask(q):
            return m.call(sock, q)[0]["output"]

        if not carrier:
            for cmd in (
                m.EDIT + "interface link12\n" + ("no shutdown" if up else "shutdown")
            ).splitlines():
                ask(cmd)
        before = len(lab.log(R))
        t = m.now()
        if carrier:
            lab.ip("r2", "link set link21 " + ("up" if up else "down"))
        else:
            ask("commit")
        submit = m.now() - t
        interface = rib = None
        while True:
            state = ask("show interface link12")
            if ("oper=" + ("Up" if up else "Down")) in state:
                interface = interface or m.now() - t
                expected = "Static via" if up else "not found"
                if expected in ask(stream.point):
                    rib = rib or m.now() - t
                    status = ask("show system status")
                    v = re.search(r"RIB sync=Ready version=(\d+)", status)
                    if (
                        v
                        and f"Forwarding sync=Ready route=Ready rib=Some({v[1]}) owned={count} "
                        in status
                        and expected in ask(stream.fib + " " + m.DEST)
                    ):
                        break
            assert m.now() - t < 60e9, state
            m.sleep(0.0005)
        fib = m.now() - t
        verify(lab, count)
        m.emit(
            **meta,
            kind=kind,
            submit=submit,
            interface=interface,
            rib=rib,
            fib=fib,
            confirmed=m.now() - t,
            status=status,
            events=m.events(lab, before),
        )


def boot(lab, meta):
    t = m.now()
    lab.start(R)
    cli = m.now() - t
    m.wait(lambda: "fib_us=" in lab.log(R), 90)
    n = meta["n"]
    m.ready(lab, n)
    verify(lab, n)
    log = lab.log(R)
    fields = {k: int(v) for k, v in re.findall(r"\b(\w+_us|tasks|workers)=(\d+)", log)}
    m.sleep(0.2)
    measure(lab, meta, "boot", lambda: (m.sleep(1), dict(cli=cli, **fields))[1])


def scenario(lab, meta):
    n = meta["n"]
    if not n:
        return

    def change(kind, edit, count=n, gw=m.GW):
        update(lab, meta, kind, edit, count, gw)

    if n >= 1000:
        change("delete", m.routes(0, 1, True), n - 1, None)
        change("add", m.routes(0, 1))
        with m.connect(lab.file(R, "sock")) as s:
            m.call(s, m.EDIT.strip())
            t = m.now()
            s.sendall(stream.frame(m.routes(0, 1).strip()))
            reply = stream.receive_frame(s)
            rejected = m.now() - t
            assert not reply["ok"] and "duplicate static route" in reply["error"]
            m.call(s, "abort")
            m.emit(**meta, kind="duplicate", rejected=rejected, error=reply["error"])
        change("noop", m.routes(0, 1, True) + m.routes(0, 1))
        change("unrelated", "interface lan\nmtu 1490")
    if n in (100, 1000, 10000):
        for carrier in (False, True):
            for up in (False, True):
                transition(lab, meta, carrier, up)
    if n < 1000:
        return
    change("address", "interface link12\nip address 10.0.42.1/30")
    for k in [1, 10, 100, 1000, 10000] if n == 10000 else [1]:
        add = m.routes(0, k)
        delete = m.routes(0, k, True)
        if k > 1:
            change(f"del{k}", delete, n - k, None)
            verify(lab, n, skip=k)
            change(f"add{k}", add)
            verify(lab, n)
        change(f"mod{k}", delete + add.replace(m.GW, m.ALT), n, m.ALT)
        verify(lab, n, k)
        change(f"restore{k}", delete.replace(m.GW, m.ALT) + add)
        verify(lab, n)
    if meta["tag"] == "T":
        pos = len(lab.log(R))
        with m.connect(lab.file(R, "sock")) as s:
            for cmd in (stream.rib, stream.fib):
                assert stream.query(s, cmd)[-1] == n
        print(lab.log(R)[pos:])


def writes(lab, meta):
    """Same UDS version and ownership predicate as T33 P6, without readers."""
    n = meta["n"]
    with m.connect(lab.file(R, "sock")) as s:
        m.call(s, m.EDIT.strip())
        for width, reps in [(1, 40), (100, 3)]:
            for i in range(reps):
                for remove in (True, False):
                    start = m.now()
                    for line in m.routes(0, width, remove).splitlines():
                        m.call(s, line)
                    t = m.now()
                    reply, commit = m.call(s, "commit")
                    ver = re.search(r"version=(\d+)", reply["output"])[1]
                    count = n - width if remove else n
                    while True:
                        status = m.call(s, "show system status")[0]["output"]
                        v = re.search(
                            r"RIB sync=Ready version=(\d+) config=Some\((\d+)\)", status
                        )
                        if (
                            v
                            and v[2] == ver
                            and f"Forwarding sync=Ready route=Ready rib=Some({v[1]}) owned={count} "
                            in status
                        ):
                            break
                        assert m.now() - t < 60e9, status
                        m.sleep(0.0003)
                    end = m.now()
                    m.emit(
                        **meta,
                        kind=("solo-del" if remove else "solo-add") + str(width),
                        commit=commit,
                        visible=end - t,
                        elapsed=end - start,
                    )
    verify(lab, n)


def queries(lab, meta):
    measure(lab, meta, "writes", lambda: writes(lab, meta))

    def batch(name, cmds, reps):
        measure(
            lab, meta, name + "-cost", lambda: stream.batch(lab, meta, name, cmds, reps)
        )

    for clients in [1, 4, 8, 16] if meta["mode"] == "2" else [4]:
        for name, cmd in [("rib", stream.rib), ("fib", stream.fib)]:
            batch(f"{name}-point{clients}", [cmd + " " + m.DEST] * clients, 32)
            batch(f"{name}-all{clients}", [cmd] * clients, 4)
        batch(f"if{clients}", ["show interface"] * clients, 12)
        batch(
            f"mix{clients}",
            (stream.mix * 4)[:clients] if clients > 1 else [stream.rib],
            4,
        )
    if meta["mode"] == "2":
        batch("candidates", [stream.rib + " candidates"], 3)
        batch("report", ["show ip forwarding status"], 3)
        batch("P8", stream.mix, 2)
        stream.cancel(lab, meta)
    measure(lab, meta, "mixed", lambda: stream.mutations(lab, meta))


def interfaces(lab, meta):
    n = meta["ports"]
    data = "".join(f"link add dev p{i} type dummy\n" for i in range(n))
    subprocess.run(
        ["ip", "-n", lab.ns[R], "-batch", "-"], input=data, text=True, check=True
    )
    lab.start(R)
    lab.cli(
        R,
        m.EDIT
        + "".join(f"interface p{i}\nno shutdown\nexit\n" for i in range(n))
        + "commit\nsave",
    )

    def applied():
        return lab.cli(R, "show system status").count(" Applied") == n

    m.wait(applied, 120)
    m.finish(lab, R)
    for trial in range(rounds):
        boot(lab, dict(meta, trial=trial))
        m.wait(applied, 120)
        m.emit(**meta, trial=trial, kind="ports", **stats(lab))
        m.finish(lab, R)


def run(test, tag, n):
    m.nos_lab.ROUTER = root / tag / "nos-router"
    m.configure("2")
    with m.sandbox() as lab:
        if test == "ports":
            interfaces(lab, dict(n=0, tag=tag, mode="2", ports=n))
            return
        lab.ip("r2", "link set link21 up")
        lab.ip("a", "link set eth0 up")
        if n:
            lab.start(R)
            lab.cli(R, base + m.routes(0, n) + "commit\nsave")
            stream.consistent(lab, n)
            m.finish(lab, R)
        modes = (
            ["current", "1", "2", "4", "auto"]
            if test == "runtime" or not n
            else (
                (["current", "2"] if n == 1 else ["current"])
                if test == "idle"
                else ["2"]
            )
        )
        for trial in range(rounds):
            for mode in modes[trial % len(modes) :] + modes[: trial % len(modes)]:
                m.configure(mode)
                meta = dict(n=n, trial=trial, mode=mode, tag=tag)
                boot(lab, meta)
                if test == "runtime":
                    queries(lab, meta)
                elif test == "route":
                    scenario(lab, meta)
                m.emit(**meta, kind="exit", stop=m.finish(lab, R))
                if "10.0.42.1/30" in lab.ip(R, "address show dev link12"):
                    lab.ip(R, "address del 10.0.42.1/30 dev link12")


if __name__ == "__main__":
    test, tag, n, rounds = sys.argv[1:]
    rounds = int(rounds)
    run(test, tag, int(n))
