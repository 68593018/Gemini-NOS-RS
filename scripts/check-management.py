"""Verify independent CLI, kernel and host observations and summarize resources."""
from pathlib import Path
from statistics import median
import re
import sys

for name in sys.argv[1:]:
    log = Path(name).read_text()
    mode = re.search(r"^PASS (functional|scale|stress)$",log,re.M)[1]
    print(mode)
    for node, n in [("r1",3),("r2",4),("r3",3)]:
        assert f"{node} empty Running version=0" in log
        assert f"{node} show interface status Interface sync=Ready" in log
        assert f"{node} show ip route RIB sync=Ready" in log
        chunk=log.split(f"{node} show ip fib FIB confirmed")[1].split(f"{node} show ip forwarding status")[0]
        assert chunk.count("table=254")==n
        assert f"{node} socket removed, kernel routes only" in log
        idle=re.findall(rf"^{node} fd=(\d+) tasks=0",log,re.M)
        assert len(idle)==2 and idle[0]==idle[-1]
    for pair in ["a b","b a"]:
        assert f"ping {pair} reachable True" in log and f"TCP verified 65536 bytes {pair}" in log
    assert "removed t13-" in log
    if mode=="functional":
        for text in ["PASS framing timeout", "PASS interactive", "loser error: Conflict",
                     "PASS Startup corrupt", "interface absent", "ping a b reachable False",
                     "192.168.3.0/24 Conflict", "PASS conflict rollback", "Unresolved"]:
            assert text in log,text
    elif mode=="scale":
        assert log.count("bench ")==11 and "slow response timeout" in log
        for n in (100,1000,10000):
            assert f"installed {n} " in log
    else:
        elapsed=float(re.search(r"stress elapsed (\S+)",log)[1])
        assert elapsed>=300
        cycles=log.count("cycle ")
        rss=[int(v) for v in re.findall(r"^r1 fd=12 tasks=4 rss_kib=(\d+)",log,re.M)]
        restarts=log.count("r1 fd=11 tasks=3")
        assert len(rss)==cycles and restarts==(cycles+9)//10
        print("seconds",elapsed,"cycles",cycles,"restarts",restarts)
        print("R1 KiB first/last 20 medians, min/max",median(rss[:20]),median(rss[-20:]),min(rss),max(rss))
    print("PASS",mode)
