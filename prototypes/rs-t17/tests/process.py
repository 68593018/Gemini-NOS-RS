"""Run from the prototype root. Assert lifecycle events, not fixed readiness delays."""
import contextlib
import json
import os
from pathlib import Path
import re
import signal
import subprocess as sp
import sys
import tempfile
import time

clock = time.monotonic
profile = os.getenv("PROFILE", "release")


def emit(**fields):
    print(json.dumps(fields), flush=True)


def usage(p):
    root = Path("/proc", str(p.pid))
    mem = (root/"smaps_rollup").read_text()
    return dict(pid=p.pid, threads=len(list((root/"task").iterdir())), fd=len(list((root/"fd").iterdir())),
                **{k: int(re.search(rf"^{k}:\s+(\d+)", mem, re.M)[1]) for k in ("Rss", "Pss", "Private_Dirty")})


@contextlib.contextmanager
def launch(name, mode, fail=""):
    with tempfile.TemporaryDirectory() as temp:
        log = Path(temp)/"log"
        start = clock()
        with log.open("w") as output:
            p = sp.Popen([f"target/{profile}/lab-{name}", mode], stderr=output,
                         env=os.environ | {"LAB_FAIL": fail})
        try:
            yield p, log, start
        finally:
            if p.poll() is None:
                p.terminate()
                try:
                    p.wait(timeout=5)
                except sp.TimeoutExpired:
                    p.kill()
                    p.wait()


def ready(p, log, start, marker):
    while marker not in log.read_text():
        assert p.poll() is None and clock()-start < 15, log.read_text()
        time.sleep(.001)
    return round(1e6*(clock()-start))


def stop(p, log, sig):
    start = clock()
    p.send_signal(sig)
    status = p.wait(timeout=10)
    us = round((clock()-start)*1e6)
    text = log.read_text()
    assert status == 0 and sig.name in text and "shutdown remaining=0 " in text, text
    started = re.findall(r"^start (.*)$", text, re.M)
    assert re.findall(r"^joined (\S+) Ok\(Ok\(\(\)\)\)$", text, re.M) == started[::-1], text
    assert text.count("prepared config=") == 1
    assert text.rfind("init ") < text.index("prepared config=") < text.index("start ")
    return dict(stop_us=us, log=text)


def once(name, mode, i, expect):
    with launch(name, mode) as (p, log, start):
        us = ready(p, log, start, "fib writes=" if "forwarding" in expect else "\nready\n")
        text = log.read_text()
        names = re.findall(r"^init lab-(.*)$", text, re.M)
        assert sorted(names) == sorted(expect.split()), text
        assert ("show fib" in text) == ("forwarding" in expect)
        assert ("show platform" in text) == ("view" in expect)
        emit(name=name, mode=mode, iteration=i, ready_us=us, **usage(p),
             **stop(p, log, signal.SIGINT if i % 2 else signal.SIGTERM))


def failures(mode):
    for point, joined in [("init", []), ("start", ["route", "interface"]),
                          ("exit", ["forwarding", "route", "interface"])]:
        with launch("full", mode, point) as (p, log, _):
            assert p.wait(timeout=10) != 0
            text = log.read_text()
            assert f"injected {point}" in text and "shutdown remaining=0 " in text, text
            assert re.findall(r"^joined lab-(\w+)", text, re.M) == joined, text
            emit(failure=point, mode=mode, log=text)


def soak():
    with contextlib.ExitStack() as stack:
        jobs = [stack.enter_context(launch("full", m)) for m in ("current", "multi-2")]
        for p, log, t in jobs:
            ready(p, log, t, "fib writes=")
        t = clock()
        i = 0
        while clock()-t < 600:
            for p, log, _ in jobs:
                assert p.poll() is None, log.read_text()
                count, seq, value = map(int, re.findall(r"fib writes=(\d+) seq=(\d+) value=(\d+)", log.read_text())[-1])
                assert 2*seq+1 == value and seq >= count
                emit(elapsed=clock()-t, seq=seq, writes=count, **usage(p))
            once("edge", ("current", "multi-2")[i%2], i, "interface route")
            i += 1
            time.sleep(min(5, max(0, 600-(clock()-t))))
        for p, log, _ in jobs:
            result = stop(p, log, signal.SIGTERM)
            emit(elapsed=clock()-t, pid=p.pid, **result)
            writes, last = map(int, re.search(r"forwarding writes=(\d+) last=(\d+)", result["log"]).groups())
            assert writes > 0 and last > 0 and clock()-t >= 600
        emit(passed=True, cycles=i)


if __name__ == "__main__":
    if sys.argv[1] == "soak":
        soak()
    elif sys.argv[1] == "check":
        once(sys.argv[2], "multi-2", 0, sys.argv[3])
    else:
        for mode in ("current", "multi-2"):
            failures(mode)
            for i in range(int(sys.argv[1])):
                once("edge", mode, i, "interface route")
                once("full", mode, i, "interface route forwarding view")
