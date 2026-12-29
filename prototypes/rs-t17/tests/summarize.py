"""Validate completed process and soak captures. Times in us, memory in KiB."""
import json
from pathlib import Path
import re
from statistics import median
import sys

root = Path(sys.argv[1])


def rows(name):
    return [json.loads(line) for line in (root/name).read_text().splitlines()]


runs = rows("process.jsonl")
for mode in ("current", "multi-2"):
    selected = [r for r in runs if r["mode"] == mode]
    assert sorted(r["failure"] for r in selected if "failure" in r) == ["exit", "init", "start"]
    for name in ("edge", "full"):
        group = [r for r in selected if r.get("name") == name]
        assert [r["iteration"] for r in group] == list(range(100))
        print(name, mode, len(group))
        for key in ("ready_us", "stop_us", "Rss", "fd", "threads"):
            values = sorted(r[key] for r in group)
            print(key, "min median p95 max", values[0], median(values), values[94], values[-1])
assert all("shutdown remaining=0 " in r["log"] for r in runs)

soak = rows("soak.jsonl")
assert soak[-1]["passed"] and soak[-1]["cycles"] == sum("iteration" in r for r in soak)
print("edge cycles", soak[-1]["cycles"])
ends = [r for r in soak if "elapsed" in r and "log" in r]
assert len(ends) == 2 and len({r["pid"] for r in ends}) == 2
for result in ends:
    log = result["log"]
    assert "shutdown remaining=0 " in log and result["elapsed"] >= 600
    samples = [r for r in soak if r.get("pid") == result["pid"] and "writes" in r]
    assert samples[0]["elapsed"] < 5 and samples[-1]["elapsed"] >= 590
    seq = [r["seq"] for r in samples]
    assert seq == sorted(seq) and seq[-1] > seq[0]
    writes, last = map(int, re.search(r"forwarding writes=(\d+) last=(\d+)", log).groups())
    assert writes >= samples[-1]["writes"] and last >= 2*seq[-1]
    print(log.splitlines()[0], result["elapsed"], "samples", len(samples), "writes", writes, "last", last)
    for key in ("Rss", "Private_Dirty", "fd", "threads"):
        values = [r[key] for r in samples]
        print(key, "min max end", min(values), max(values), values[-1])
