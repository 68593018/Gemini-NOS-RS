"""Nearest rank statistics and structural assertions, including warm-ups."""

import csv
import json
import math
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

root = Path(sys.argv[1])
out = Path(sys.argv[2])
out.mkdir(exist_ok=True, parents=True)
perf = root / "perf"


def rows(file):
    return [
        json.loads(line[5:])
        for line in file.read_text().splitlines()
        if line.startswith("DATA ")
    ]


def writer(name, header):
    w = csv.writer((out / (name + ".csv")).open("w"), lineterminator="\n")
    w.writerow(header.split())
    return w


def stats(values):
    v = sorted(values)
    assert len(v) >= 5
    return [len(v)] + [v[math.ceil(q * len(v)) - 1] for q in (0.5, 0.95, 0.99, 1)]


quantiles = "samples p50 p95 p99 max"
mem = defaultdict(list)
for line in (perf / "memory").read_text().splitlines():
    if line.startswith("MEM,"):
        _, n, i, case, width, count, ns = line.split(",")
        assert width == count
        if int(i):
            mem[n, case, width].append(int(ns))
assert len(mem) == 28
w = writer("memory", "routes case width " + quantiles)
for k, v in mem.items():
    w.writerow([*k, *stats(v)])

groups = defaultdict(list)
fields = [
    "keys",
    "rib_scan",
    "fib_scan",
    "route_dump",
    "overflow",
    "fw_writes",
    "fib_ops",
]
structure = writer("structure", "routes trial case width " + " ".join(fields))
for n in [1000, 10000]:
    for i in range(6):
        for tag in ("normal", "A", "B", "B-trace"):
            file = perf / f"{tag}-{n}-{i}"
            assert file.read_text().splitlines()[-1].startswith("removed namespaces")
            samples = rows(file)
            if tag != "normal":
                assert sum(r.get("width", 0) > 0 for r in samples) == 12
            for r in samples:
                case = r.get("case")
                if case == "cli":
                    if i and r["clients"] == 4:
                        for row in r["samples"]:
                            groups[n, tag, r["cmd"], 0, "wall_ns"].append(row[2])
                    continue
                if case not in ("add", "modify", "delete", "start", "up", "down"):
                    continue
                width = r.get("width", 1 if case in ("add", "modify", "delete") else n)
                assert (r["n"], r["trial"]) == (n, i)
                values = {
                    k: r[k]
                    for k in [
                        "commit",
                        "rib",
                        "fib",
                        "confirmed",
                        "fib_us",
                        "notify_first",
                        "notify_last",
                        "dump",
                        "Rss",
                        "Pss",
                        "cpu_s",
                    ]
                    if k in r
                }
                if "confirmed" in r:
                    values["after_fib"] = r["confirmed"] - r["fib"]
                if tag == "B-trace":
                    counts = Counter()
                    for k, v in r["events"]:
                        counts[k] += v
                    structure.writerow(
                        [n, i, case, width, *[counts[k] for k in fields]]
                    )
                    assert counts["fw_writes"] == counts["fib_ops"] == width, (
                        file,
                        case,
                        width,
                        counts,
                    )
                    if width == 1:
                        assert [counts[k] for k in fields] == [1, 0, 0, 0, 0, 1, 1], (
                            file,
                            case,
                            counts,
                        )
                    values = {
                        k: counts[k] for k in ["lookup", "diff", "ack", "fib_publish"]
                    }
                    if counts["sensed"] and counts["issued"]:
                        values["sense_from_apply"] = counts["sensed"] - counts["issued"]
                if i:
                    for k, v in values.items():
                        groups[n, tag, case, width, k].append(v)
w = writer("timing", "routes series case width metric " + quantiles)
for key, v in groups.items():
    w.writerow([*key, *stats(v)])
w = writer(
    "cold",
    "cycle interface_recoveries rib_batches rib_scans dumps losses enobufs ready_then_loss fib_us checked_us events passes writes overflows",
)
seg = []
cycles = []
for line in (perf / "cold").read_text().splitlines():
    seg.append(line)
    if not line.startswith("DATA "):
        continue
    r = json.loads(line[5:])
    if r.get("case") != "cold":
        continue
    cycles.append(r["cycle"])
    ready = seg.index("T28 fw_ready 1")
    losses = [i for i, s in enumerate(seg) if s.startswith("FW_LOSS ")]
    assert len(losses) == r["losses"]
    status = next(s for s in reversed(seg) if "Forwarding sync=Ready" in s)
    extra = [
        int(re.search(k + r": (\d+)", status)[1])
        for k in ("events", "passes", "writes", "overflows")
    ]
    w.writerow(
        [
            r["cycle"],
            r["recoveries"],
            len(r["batches"]),
            seg.count("T28 rib_scan 1"),
            seg.count("T28 route_dump 1"),
            len(losses),
            sum("ENOBUFS" in seg[i] for i in losses),
            int(any(i > ready for i in losses)),
            r["fib_us"],
            r["checked_us"],
            *extra,
        ]
    )
    seg = []
assert cycles == list(range(20))
assert (
    len([s for s in (root / "diff").read_text().splitlines() if s.startswith("CHECK ")])
    == 1000
)
assert (root / "diff").read_text().endswith("PASS 304242 1000\n")
print("PASS memory, production, diagnostic, cold, replay counts")
