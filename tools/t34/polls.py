"""Observe T33 status requests without changing the server or polling interval."""
from paired import stream, m, R, root

call, emit = m.call, m.emit
polls = []


def observed(sock, cmd, *args, **kw):
    result = call(sock, cmd, *args, **kw)
    if cmd == "commit":
        polls.clear()
    if cmd == "show system status":
        polls.append(result[1])
    return result


def output(**row):
    if row.get("kind") in ("P6-add", "P6-del"):
        row["polls"] = list(polls)
    emit(**row)


m.call = observed
m.emit = output
n = 10000
with m.sandbox() as lab:
    lab.ip("r2", "link set link21 up")
    lab.ip("a", "link set eth0 up")
    m.nos_lab.ROUTER = root / "B/nos-router"
    m.nos_lab.CLIENT = root / "B/nos-cli"
    lab.start(R)
    lab.cli(R, m.configuration(R).rsplit("\n", 1)[0] + "\n" + m.routes(0, n) + "commit\nsave")
    stream.consistent(lab, n)
    m.finish(lab, R)
    # C is a second invocation of exactly A. Balance position in a Latin square.
    for trial in range(13):
        for side in ("ABC", "BCA", "CAB")[trial % 3]:
            m.nos_lab.ROUTER = root / ("A" if side == "C" else side) / "nos-router"
            lab.start(R)
            stream.consistent(lab, n)
            m.sleep(.2)
            stream.mutations(lab, dict(n=n, trial=trial, side=side, tag="B"))
            m.finish(lab, R)
            if "10.0.42.1/30" in lab.ip(R, "address show dev link12"):
                lab.ip(R, "address del 10.0.42.1/30 dev link12")
