"""Independent load windows. Sample /proc outside the server."""

from threading import Event, Thread

from m2_accept import udp
from product import R, base, m, root, stats, stream, verify, writes
from verify_router import traffic


def sample(lab, meta, kind, fn):
    done = Event()
    rows = []

    def read():
        while not done.is_set():
            if R in lab.children and lab.children[R].poll() is None and lab.pid(R):
                try:
                    rows.append([m.now(), stats(lab)])
                except FileNotFoundError:
                    pass
            done.wait(0.01)

    t = Thread(target=read)
    t.start()
    try:
        fn()
        m.sleep(0.05)
    finally:
        done.set()
        t.join()
    assert len(rows) > 1
    m.emit(**meta, kind=kind, points=rows)


def packets():
    with m.sandbox() as lab, m.ThreadPoolExecutor(4) as pool:
        m.initial(lab)
        lab.cli(R, m.EDIT + m.routes(0, 9999) + "commit")
        m.ready(lab, 10000)
        done = Event()
        gate = m.Barrier(5)

        def read(cmd):
            with m.connect(lab.file(R, "sock")) as s:
                assert stream.query(s, cmd)[-1] == 10000
                gate.wait(20)
                i = 0
                while not done.is_set():
                    assert stream.query(s, cmd)[-1] == 10000
                    i += 1
                return i

        jobs = [pool.submit(read, cmd) for cmd in stream.mix]
        gate.wait(20)
        try:
            traffic(lab)
            udp(lab)
        finally:
            done.set()
        counts = [job.result() for job in jobs]
        assert min(counts) > 0
        print("PASS packets", counts)
        for node in m.NODES:
            m.finish(lab, node)


m.nos_lab.ROUTER = root / "B/nos-router"
m.configure("2")
packets()
n = 10000
with m.sandbox() as lab:
    lab.ip("r2", "link set link21 up")
    lab.ip("a", "link set eth0 up")
    lab.start(R)
    lab.cli(R, base + m.routes(0, n) + "commit\nsave")
    stream.consistent(lab, n)
    m.finish(lab, R)
    for trial in range(6):
        meta = dict(n=n, trial=trial, tag="B", mode="2")

        def boot():
            lab.start(R)
            stream.consistent(lab, n)

        sample(lab, meta, "startup", boot)
        sample(
            lab, meta, "four", lambda: stream.batch(lab, meta, "mix", stream.mix, 12)
        )
        sample(lab, meta, "updates", lambda: writes(lab, meta))
        sample(
            lab, meta, "remove", lambda: m.change(lab, m.routes(0, n, True), 0, None)
        )
        sample(lab, meta, "install", lambda: m.change(lab, m.routes(0, n), n, m.GW))
        verify(lab, n)
        sample(lab, meta, "mixed", lambda: stream.mutations(lab, meta))
        verify(lab, n, 1)
        m.finish(lab, R)
        lab.ip(R, "address del 10.0.42.1/30 dev link12")
