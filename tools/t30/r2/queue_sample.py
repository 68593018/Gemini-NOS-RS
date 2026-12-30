"""One extra cold start. Read queue sizes, never resize the sockets."""

from pathlib import Path

import lab as m

R = m.R
m.nos_lab.ROUTER = Path("target/r2/nos-router").resolve(strict=True)
m.configure("2")
with m.sandbox() as lab:
    for node in m.NODES:
        lab.start(node)
    for node in ("r2", "r3"):
        lab.cli(node, m.configuration(node) + "\ncommit")
    lab.cli(
        R,
        m.configuration(R).rsplit("\n", 1)[0]
        + "\n"
        + m.routes(0, 10000)
        + "commit\nsave",
    )
    m.ready(lab, 10000)
    m.finish(lab, R)
    start = m.now()
    lab.start(R)
    pid = lab.pid(R)
    proc = Path("/proc", str(pid))
    assert (proc / "ns/net").samefile(Path("/run/netns", lab.ns[R]))
    sockets = {p.readlink().name for p in (proc / "fd").iterdir()}
    while m.now() - start < 2e9:
        for line in (proc / "net/netlink").read_text().splitlines()[1:]:
            cols = line.split()
            if (
                cols[1] == "0"
                and int(cols[3], 16) & 64
                and "socket:[" + cols[-1] + "]" in sockets
            ):
                print("QUEUE", m.now() - start, cols[2], cols[3], cols[4], cols[-2])
        m.sleep(0.001)
    m.ready(lab, 10000)
    print(lab.cli(R, "show system status"))
    for node in m.NODES:
        m.finish(lab, node)
