"""Extend the T28 lifecycle in the original M2 namespaces."""

import lab as m
from lab import Barrier, R, ThreadPoolExecutor
from verify_router import traffic

mode, seconds = m.sys.argv[1:]
m.configure(mode)
m.nos_lab.ROUTER = m.Path("target/t35/B/nos-router").resolve()
m.nos_lab.CLIENT = m.Path("target/t35/B/nos-cli").resolve()
with m.sandbox() as lab, ThreadPoolExecutor(4) as pool:
    m.initial(lab)
    for i in range(50):
        stop = m.finish(lab, R)
        lab.start(R)
        m.check(lab, R)
        m.emit(case="restart", mode=mode, cycle=i + 1, stop=stop, **m.resources(lab))
    m.change(lab, "interface link12\nip address 10.0.42.1/30", 1, None)
    import verify_router

    verify_router.COUNTS[R] = 4  # secondary connected prefix
    start = m.monotonic()
    i = queries = 0
    add = m.routes(0, 1)
    delete = m.routes(0, 1, True)
    other = add.replace(m.GW, m.ALT)

    def read(cmd, gate, done):
        with m.connect(lab.file(R, "sock")) as sock:
            gate.wait(15)
            n = 0
            while n < 8 or not done.is_set():
                assert "Connected" in m.call(sock, cmd)[0]["output"]
                n += 1
            return n

    from threading import Event

    while m.monotonic() - start < int(seconds):
        gate, done = Barrier(5), Event()
        jobs = [
            pool.submit(read, cmd, gate, done)
            for cmd in ["show ip route", "show ip fib"] * 2
        ]
        gate.wait(15)
        try:
            m.change(lab, add, 2, m.GW)
            m.change(lab, delete + other, 2, m.ALT)
            if i % 500 == 0:
                traffic(lab)
        finally:
            done.set()
        queries += sum(j.result() for j in jobs)
        m.change(lab, "interface link12\nshutdown", 0, None)
        m.change(lab, "interface link12\nno shutdown", 2, m.ALT)
        m.change(lab, delete.replace(m.GW, m.ALT), 1, None)
        lab.cli(R, "save")
        m.check(lab, R)
        if i % 20 == 0:
            m.ping(lab)
            m.emit(
                case="sample",
                mode=mode,
                seconds=m.monotonic() - start,
                cycle=i,
                queries=queries,
                status=lab.cli(R, "show system status"),
                **m.resources(lab),
            )
        i += 1
        m.sleep(0.1)
    duration = m.monotonic() - start
    for node in m.NODES:
        m.finish(lab, node)
        print(lab.log(node))
    m.emit(
        case="finish", mode=mode, cycles=i, queries=queries, seconds=duration, live=0
    )
