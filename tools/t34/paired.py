"""Run via tools/t30/r2/net.sh. Both revisions use T33's streaming protocol."""
import re
import sys
from pathlib import Path

sys.path.insert(0, "tools/t33")
import perf as stream
from perf import m, R

root = Path("target/t34").resolve()
stream.root = root


def start(lab, meta):
    lab.start(R)
    m.wait(lambda: "fib_us=" in lab.log(R), 90)
    fields = {k: int(v) for k, v in re.findall(r"\b(\w+_us)=(\d+)", lab.log(R))}
    assert f"confirmed_rows={meta['n'] + 2} " in lab.log(R)
    stream.consistent(lab, meta["n"])
    m.sleep(.2)
    before = m.resources(lab)
    t = m.now()
    m.sleep(1)
    after = m.resources(lab)
    idle = 100 * (after["scheduled_ns"] - before["scheduled_ns"]) / (m.now() - t)
    m.emit(**meta, kind="boot", **fields, idle=idle, **after)


def run(n):
    with m.sandbox() as lab:
        lab.ip("r2", "link set link21 up")
        lab.ip("a", "link set eth0 up")
        m.nos_lab.ROUTER = root / "B/nos-router"
        m.nos_lab.CLIENT = root / "B/nos-cli"
        lab.start(R)
        lab.cli(R, m.configuration(R).rsplit("\n", 1)[0] + "\n" + m.routes(0, n) + "commit\nsave")
        stream.consistent(lab, n)
        m.finish(lab, R)
        for trial in range(6):
            for side in ("AB" if trial % 2 == 0 else "BA"):
                m.nos_lab.ROUTER = root / side / "nos-router"
                # tag B means paged responses in the T33 assertions.
                meta = dict(side=side, n=n, trial=trial, tag="B")
                start(lab, meta)
                if n == 10000:
                    for op, edit, count, gw in [
                        ("delete", m.routes(0, 1, True), n - 1, None),
                        ("add", m.routes(0, 1), n, m.GW),
                        ("prepare", "interface link12\nip address 10.0.42.1/30", n, m.GW),
                        ("modify", m.routes(0, 1, True) + m.routes(0, 1).replace(m.GW, m.ALT), n, m.ALT),
                    ]:
                        result = m.change(lab, edit, count, gw)
                        m.emit(**meta, kind=op, **result)
                    m.finish(lab, R)
                    lab.ip(R, "address del 10.0.42.1/30 dev link12")
                    lab.start(R)
                    stream.consistent(lab, n)
                    stream.batch(lab, meta, "mix", stream.mix, 8)
                    stream.cancel(lab, meta)
                    stream.mutations(lab, meta)
                m.finish(lab, R)
                if "10.0.42.1/30" in lab.ip(R, "address show dev link12"):
                    lab.ip(R, "address del 10.0.42.1/30 dev link12")


if __name__ == "__main__":
    if sys.argv[1:] == ["pause"]:
        stream.run(10000, "pause")
    else:
        run(1)
        run(10000)
