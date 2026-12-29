"""Validate archived lifecycle and soak evidence independently of live tests."""
from collections import Counter
import json
from pathlib import Path
import re
from statistics import median
import sys

root = Path(sys.argv[1])


def records(name):
    lines = (root/name).read_text().splitlines()
    assert lines[-1].startswith("removed namespaces ")
    return [json.loads(line[5:]) for line in lines if line.startswith("DATA ")]


def shutdown(row):
    log = row["log"]
    assert re.findall(r"remaining_tasks=(\d+)", log) == ["0"]
    assert log.endswith("runtime_shutdown=complete\n")
    assert re.findall(r"stopped (\w+)", log) == ["Management", "Forwarding", "Route", "Interface"]
    return tuple(map(int, re.search(r"post_join_tasks=(\d+) drain_ns=(\d+)", log).groups()))


for m in ("current", "1", "2", "4", "auto"):
    data = records(f"life{m}.log")
    trials = [x for x in data if "trial" in x]
    assert [x["trial"] for x in trials] == list(range(len(trials))) and len(trials) >= 100
    assert {x["case"] for x in data if "trigger" in x} == {"commit", "routes", "loss"}
    assert {x["case"] for x in trials} == {"commit", "routes", "loss", "session", "save", "idle", "interrupt"}
    joined, elapsed = zip(*(shutdown(x) for x in trials))
    print(m, Counter(x["case"] for x in trials), "joined", Counter(joined), "max_ns", max(elapsed))
    for key in ("threads", "fd", "Rss", "Pss"):
        values = [x[key] for x in trials]
        print(key, min(values), median(values), max(values))

for m in ("2", "auto"):
    data = records(f"soak{m}.log")
    stops = [x for x in data if x.get("case") == "soak_shutdown"]
    assert sorted(x["node"] for x in stops) == ["r1", "r2", "r3"]
    print(m, "shutdown", [shutdown(x) for x in stops])
    end, = [x for x in data if x.get("case") == "finish"]
    assert end["elapsed"] >= 1800
    samples = [x for x in data if x.get("case") == "soak"]
    assert [x["cycle"] for x in samples] == list(range(0, end["cycles"], 10))
    assert all(x["rib"] == x["fib"] == x["n"]+3 for x in samples)
    print(m, "seconds", end["elapsed"], "cycles", end["cycles"], "samples", len(samples))
    for key in ("threads", "fd", "Rss", "Pss", "Private_Dirty"):
        values = [x[key] for x in samples]
        print(key, "range", min(values), max(values), "5min medians",
              [median(x[key] for x in samples if s <= x["elapsed"] < s+300)
               for s in range(0, 1800, 300)], "end", end[key])
