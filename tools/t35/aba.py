"""One T33 warmup and five A/B/A rounds. C is the second A."""

from product import R, base, m, root, stats, stream, verify

call, emit = m.call, m.emit
polls = []
trace = m.sys.argv[1:] == ["trace"]
offset = 0


def observed(sock, cmd, *args, **kwargs):
    global offset
    if trace and cmd == "commit":
        offset = len(lab.log(R))
    result = call(sock, cmd, *args, **kwargs)
    if cmd == "commit":
        polls.clear()
    if cmd == "show system status":
        polls.append(result[1])
    return result


def output(**row):
    if row.get("kind") in ("P6-del", "P6-add"):
        if trace:
            row["events"] = m.events(lab, offset)
        row["polls"] = polls.copy()
        # Outside visible timing, leave original status request spacing intact.
        t = m.now()
        installed = lab.ip(R, "route show exact " + m.DEST + " proto 242")
        assert (("via " + m.GW + " ") in installed) == (row["kind"] == "P6-add")
        row.update(kernel_ns=m.now() - t, installed=installed)
    emit(**row)


m.call, m.emit = observed, output
n = 10000
with m.sandbox() as lab:
    lab.ip("r2", "link set link21 up")
    lab.ip("a", "link set eth0 up")
    m.nos_lab.ROUTER = root / "B/nos-router"
    lab.start(R)
    lab.cli(R, base + m.routes(0, n) + "commit\nsave")
    stream.consistent(lab, n)
    m.finish(lab, R)
    for trial in range(6):
        for side in "T" if trace else "ABC":
            m.nos_lab.ROUTER = root / ("A" if side == "C" else side) / "nos-router"
            lab.start(R)
            stream.consistent(lab, n)
            m.sleep(0.2)
            meta = dict(n=n, trial=trial, side=side, tag="T" if trace else "B")
            before = stats(lab)
            stream.mutations(lab, meta)
            after = stats(lab)
            verify(lab, n, 1)
            emit(**meta, kind="schedule", before=before, after=after)
            m.finish(lab, R)
            lab.ip(R, "address del 10.0.42.1/30 dev link12")
