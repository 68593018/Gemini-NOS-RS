"""Check the real-kernel assertions and summarize RS-T12 runs."""
from pathlib import Path
import re
from statistics import median
import sys

for path in sys.argv[1:]:
    log = Path(path).read_text()
    mode = re.search(r"^PASS (functional|scale|stress)$", log, re.M)[1]
    print(mode)
    assert "removed t12-" in log and log.count("after stop") == 3
    assert len(re.findall(r"fd=\d+ tasks=0", log)) == 6
    for direction in ("a b", "b a"):
        assert "TCP verified 65536 bytes "+direction in log
        assert "ping "+direction+" reachable True" in log
    for node, count in [("r1", 3), ("r2", 4), ("r3", 3)]:
        assert re.search(rf"{node} check {count} .*fib={count} .*diff=0", log)
    if mode == "scale":
        for n in [100, 1000, 10000]:
            assert re.search(rf"r1 scale {n+2} .*fib={n+2} linux_static={n} diff=0 .*rejected: 0",log)
        print("scale verified 100 1000 10000")
        continue
    cycles = len(re.findall(r"^cycle [0-9]+ PASS$", log, re.M))
    assert cycles >= 2 and log.count("conflict 3 ") == 2*cycles
    assert log.count("diff=1") == 2*cycles
    assert log.count("candidate 3 ") == log.count("slow 3 ") == cycles
    assert log.count("ping a b reachable False") == 2*cycles
    print("cycles", cycles, "conflict checks", 2*cycles)
    for dev in ("link12", "link32"):
        values = [float(v) for v in re.findall(dev+r" up control_ms \S+ probe_ms (\S+)", log)]
        print(dev, "up probe ms median/max", round(median(values),3), round(max(values),3))
    if mode == "functional":
        for item in ("route-restart 3", "kernel_lifecycle ... ok", "cleanup failure", "history and local",
                     "overflows: 1", "Failed(", "Conflict", "rebound Report"):
            assert item in log, item
    else:
        elapsed = float(re.search(r"stress elapsed (\S+)",log)[1])
        assert elapsed >= 300
        print("elapsed", elapsed)
        for node in ("r1", "r2", "r3"):
            samples = re.findall(rf"^{node} .*?cpu_ticks=.*\nfd=(\d+) tasks=(\d+) VmRSS:\s+(\d+)",log,re.M)
            assert samples and all(t == "3" for _,t,_ in samples)
            rss = [int(r) for _,_,r in samples]
            print(node, "samples",len(samples),"fd", sorted({fd for fd,_,_ in samples}),
                  "RSS KiB first/last 20 median, min/max", median(rss[:20]),median(rss[-20:]),min(rss),max(rss))
    print("PASS", mode)
