"""RS-T15.1 release product harness. Run under sudo in disposable namespaces."""
import sys
import os
import re
from pathlib import Path
from perf_lab import (Lab, R, emit, sandbox, seed, start, mixed, query, resources,
                      clock, routes, wait, ready, soak, instances, backlog)
from perf_uds import connect, call, frame


def configure(mode):
    Lab.runtime_args = (("--runtime", "current") if mode == "current" else
                        ("--runtime", "multi", "--workers", mode))
    emit(mode=mode, affinity=sorted(os.sched_getaffinity(0)))


def workers(lab):
    root = Path("/proc", str(lab.pid(R)), "task")
    return {t.name: dict(ns=int((t/"schedstat").read_text().split()[0]),
                         affinity=sorted(os.sched_getaffinity(int(t.name))),
                         cpu=int((t/"stat").read_text().split()[38]))
            for t in root.iterdir() if (t/"comm").read_text().strip() == "nos-runtime"}


def measure(lab, meta, k, reps):
    # No blocking I/O jobs between restart and this sample. All extra threads
    # must be runtime workers. Enclose both schedstat reads in the wall interval.
    before = resources(lab)
    t = clock()
    first = workers(lab)
    query(lab, meta, "show ip fib", k, reps)
    last = workers(lab)
    duration = clock()-t
    after = resources(lab)
    count = int(re.search(r"workers=(\d+)", lab.log(R))[1])
    assert first.keys() == last.keys() and len(first) == count == after["threads"]-1
    delta = {tid: last[tid]["ns"]-w["ns"] for tid, w in first.items()}
    emit(case="cpu", **meta, k=k, first=first, last=last, worker_ns=delta,
         wall_s=duration, worker_cores=sum(delta.values())/1e9/duration,
         cpu_pct=100*(after["cpu_s"]-before["cpu_s"])/duration,
         switches=after["switches"]-before["switches"], before=before, after=after)


def performance(mode):
    from perf_lab import verify_sockets, transaction, check_routes
    for n in (0, 100, 1000, 10000):
        with sandbox() as lab:
            seed(lab, n)
            meta = dict(n=n, variant=mode)
            start(lab, n, meta, 1)
            verify_sockets(lab, mode, "startup")
            if n:
                for k in (1, 4, 8, 16):
                    measure(lab, meta, k, max(8, 64//k))
                for trial in range(3):
                    mixed(lab, dict(meta, trial=trial), 4)
                transaction(lab, meta)
                # Hold concurrent RIB readers while committing one route.
                from perf_lab import background
                with background(lab, 4) as reads, connect(lab.file(R, "sock")) as s:
                    for i in range(10):
                        call(s, "configure terminal")
                        call(s, routes(n, n+1, bool(i%2)).strip())
                        before = resources(lab)
                        t = clock()
                        call(s, "commit")
                        ready(lab, n+1-i%2)
                        emit(case="delta", **meta, edit=i, ms=1000*(clock()-t),
                             before=before, after=resources(lab))
                assert sum(reads)
                emit(case="readers", **meta, reads=reads)
                check_routes(lab, n)
            lab.stop(R)
            emit(case="stop", **meta, log=lab.log(R))
            assert "proto 242" not in lab.ip(R, "route")
    instances(3, 0, mode)


if __name__ == "__main__":
    case, mode = sys.argv[1:3]
    configure(mode)
    if case == "soak":
        soak(int(sys.argv[3]), 1800)
    elif case == "performance":
        performance(mode)
    elif case == "smoke":
        with sandbox() as lab:
            seed(lab, 100)
            lab.start(R)
            ready(lab, 100)
            measure(lab, dict(n=100, variant=mode), 4, 3)
            lab.stop(R)
            emit(case="stop", log=lab.log(R))
            assert "runtime_shutdown=complete" in lab.log(R)
            assert not lab.ip(R, "route show proto 242")
    elif case == "network":
        from perf_traffic import run
        run(0, True)
        backlog()
    else:
        raise ValueError(case)
