"""RS-T28 M2 fixture with isolated test binaries and extra cold/mixed operations."""

from pathlib import Path
import re, sys
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
import lab as m


def select(tag):
    m.nos_lab.ROUTER = Path("target/t29", tag, "nos-router").resolve(strict=True)


m.select = select
R = m.R


def exercise(tag, n, trial, cold):
    select(tag)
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
            + m.routes(0, n)
            + "commit\nsave",
        )
        m.ready(lab, n)
        for i in range(cold):
            m.finish(lab, R)
            for port in ("lan", "link12"):
                m.wait(lambda: "state UP" in lab.ip(R, "link show dev " + port))
            start = m.now()
            lab.start(R)
            m.wait(lambda: "fib_us=" in lab.log(R), 90)
            # First readiness may be followed by a loss while the kernel drains.
            # Require consistent Ready snapshots around both table reads.
            attempts = 0
            while True:
                m.ready(lab, n)
                before = lab.cli(R, "show system status")
                count = lab.ip(R, "route show proto 242").count("via ")
                lines = len(lab.cli(R, "show ip fib").splitlines())
                status = lab.cli(R, "show system status")
                log = lab.log(R)
                versions = re.findall(r"RIB_BATCH (\d+) (\d+)", log)
                v = int(versions[-1][0])

                def matches(s):
                    return (
                        s.count("sync=Ready") == 3
                        and f"RIB sync=Ready version={v} " in s
                        and f"route=Ready rib=Some({v}) owned={n} " in s
                    )

                if (
                    count == n
                    and lines == n + 3
                    and matches(before)
                    and matches(status)
                ):
                    break
                attempts += 1
                print("TRANSIENT", before, status, count, lines)
                assert m.now() - start < 90e9
            checked_us = (m.now() - start) // 1000
            print(log, status)
            m.emit(
                case="cold",
                checked_us=checked_us,
                retries=attempts,
                tag=tag,
                n=n,
                trial=trial,
                cycle=i,
                batches=versions,
                recoveries=int(re.search(r"recoveries=(\d+)", status)[1]),
                enobufs="ENOBUFS" in status + log,
                version=v,
                losses=int(re.search(r"losses: (\d+)", status)[1]),
                fib_us=int(re.search(r"fib_us=(\d+)", log)[1]),
            )
        if not cold:
            path = lab.file(R, "sock")
            gate = Barrier(5)

            def read(_):
                with m.connect(path) as sock:
                    gate.wait(timeout=15)
                    samples = []
                    for _ in range(64):
                        r, ns = m.call(sock, "show ip route 198.18.0.1/32")
                        assert "Static via" in r["output"]
                        samples.append(ns)
                    return samples

            with ThreadPoolExecutor(4) as pool:
                jobs = [pool.submit(read, j) for j in range(4)]
                gate.wait(timeout=15)
                timing = m.change(lab, m.routes(0, 1, True), n - 1, None)
                samples = [j.result() for j in jobs]
                m.emit(
                    case="mixed", tag=tag, n=n, trial=trial, samples=samples, **timing
                )
            m.change(lab, m.routes(0, 1), n, m.GW)
            for width in (10, 100, 1000):
                for remove in (True, False):
                    result = m.change(
                        lab,
                        m.routes(0, width, remove),
                        n - width if remove else n,
                        None if remove else m.GW,
                    )
                    m.emit(
                        case="batch",
                        width=width,
                        remove=remove,
                        tag=tag,
                        n=n,
                        trial=trial,
                        **result,
                    )
        for node in m.NODES:
            m.finish(lab, node)


def stress(mode, seconds):
    # Reuse the restart and topology assertions. Keep four independent sessions
    # active during each addition, reading an unaffected connected prefix.
    change = m.change
    cycles = 0

    def mixed(lab, edit, count, gateway):
        nonlocal cycles
        if edit != m.routes(0, 1):
            return change(lab, edit, count, gateway)
        gate = Barrier(5)

        def reader(_):
            with m.connect(lab.file(R, "sock")) as sock:
                gate.wait(timeout=30)
                for _ in range(8):
                    r, _ = m.call(sock, "show ip route 192.168.1.0/24")
                    assert "Connected" in r["output"]

        jobs = [pool.submit(reader, j) for j in range(4)]
        gate.wait(timeout=30)
        result = change(lab, edit, count, gateway)
        for job in jobs:
            job.result()
        cycles += 1
        return result

    with ThreadPoolExecutor(4) as pool:
        m.change = mixed
        m.stability(mode, seconds)
    print("PASS concurrent", cycles, cycles * 32)


if __name__ == "__main__":
    cmd, tag, *args = sys.argv[1:]
    if cmd == "diff":
        m.compare(tag)
    elif cmd == "soak":
        stress(tag, int(args[0]))
    elif cmd == "normal":
        m.run(tag, *map(int, args))
    else:
        exercise(tag, *map(int, args))
