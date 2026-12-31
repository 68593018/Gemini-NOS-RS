"""Read extracted T31 evidence. Round zero is warm-up. All time fields ns unless marked."""

import csv
import json
import math
import re
import sys
from collections import defaultdict
from pathlib import Path

root = Path(sys.argv[1])
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
metrics = defaultdict(list)


def emit(tag, n, case, metric, x, iteration):
    if iteration:
        metrics[(tag, n, case, metric)].append(x)


def records(path):
    return [
        json.loads(s[5:])
        for s in path.read_text().splitlines()
        if s.startswith("DATA ")
    ]


def table(name, header):
    w = csv.writer((out / name).open("w"), lineterminator="\n")
    w.writerow(header.split())
    return w


def stages(text):
    return [(k, int(t)) for k, t in re.findall(r"T31 (\w+) (\d+)", text)]


def structure(tag, n):
    source = root / f"trace{tag}{n}.log"
    rows = list(csv.reader((source.with_suffix(".csv")).open()))
    parts = source.read_text().split('write(2, "BEGIN ')
    assert len(parts) == len(rows) + 1
    for name, block in zip(["startup"] + [row[1] for row in rows], parts):
        ops = re.findall(r"nlmsg_type=RTM_(\w+)", block)
        links = ops.count("GETLINK")
        addresses = ops.count("GETADDR")
        full = block.count("ifa_index=0}")
        if tag == "B" and name != "startup":
            assert links == full == 0 and addresses == int(
                name in ("modify", "delete")
            ), (name, block)
        matrix.writerow(
            [
                tag,
                n,
                name,
                links,
                full,
                addresses - full,
                ops.count("SETLINK"),
                ops.count("NEWADDR"),
                ops.count("DELADDR"),
            ]
        )


matrix = table(
    "structure.csv",
    "tag ports case link_dump addr_full addr_filtered setlink addaddr deladdr",
)
for tag in "AB":
    for n in [10, 100, 500, 1000]:
        structure(tag, n)
        for i in range(6):
            path = root / f"{tag}-{n}-{i}.csv"
            rows = list(csv.reader(path.open()))
            assert len(rows) == 10 + (n >= 100)
            for count, case, ns, writes, updates in rows:
                assert int(count) == n
                if tag == "B":
                    width = {"init": 0, "batch10": 10, "batch100": 100, "noop": 0}.get(
                        case, 1
                    )
                    assert int(updates) == width
                    assert int(writes) == {"modify": 2, "external": 0}.get(case, width)
                emit(tag, n, case, "interface_ns", int(ns), i)
            if tag == "B":
                assert set(
                    re.findall(
                        r"recoveries (\d+)", path.with_suffix(".log").read_text()
                    )
                ) == {"0"}
            decisions = (root / f"delta-{tag}-{n}-{i}").read_text()
            for block in decisions.split("BEGIN ")[1:]:
                case = block.splitlines()[0]
                if case in ("noop", "external", "init"):
                    continue
                values = re.findall(r"DECISION (\d+)", block)
                assert values
                emit(tag, n, case, "delta_ns", sum(map(int, values)), i)
            text = (root / f"stages-{tag}-{n}-{i}").read_text()
            for block in text.split("BEGIN ")[1:]:
                case = block.splitlines()[0]
                if case not in [
                    "mtu",
                    "up",
                    "down",
                    "add",
                    "delete",
                    "modify",
                    "batch10",
                    "batch100",
                ]:
                    continue
                stamps = stages(block)
                d = dict(stamps)
                times = defaultdict(list)
                for k, t in stamps:
                    times[k].append(t)
                elapsed = sum(
                    b - a for a, b in zip(times["send"], times["reply"], strict=True)
                )
                assert elapsed > 0
                emit(tag, n, case, "sense_ns", d["sense"] - d["commit"], i)
                emit(tag, n, case, "netlink_ns", elapsed, i)
                emit(tag, n, case, "publish_ns", d["published"] - d["publishing"], i)
                emit(
                    tag,
                    n,
                    case,
                    "decision_and_observation_ns",
                    d["publishing"] - d["sense"] - elapsed,
                    i,
                )
    for i in range(6):
        for r in records(root / f"normal-{tag}-{i}"):
            if r.get("case") in ["add", "delete", "modify"]:
                for k in ["rib", "fib", "Rss", "Pss", "cpu_s"]:
                    emit(tag, 10000, "static_" + r["case"], k, r[k], i)
        for n in [1000, 10000]:
            for r in records(root / f"link-{tag}-{n}-{i}"):
                if r.get("case") in ["down", "up"]:
                    for k in ("rib", "fib"):
                        emit(tag, n, "gateway_" + r["case"], k, r[k], i)
        for n in [1, 1000, 10000]:
            text = (root / f"impact-{tag}-{n}-{i}").read_text()
            groups = re.findall(r"TRACE (True|False) (.*?)ENDTRACE", text, re.S)
            assert len(groups) == 2
            for up, block in groups:
                ticks = stages(block)
                published = min(t for k, t in ticks if k == "publishing")
                for metric in ["rib", "fib"]:
                    end = max(t for k, t in ticks if k == metric and t >= published)
                    emit(
                        tag,
                        n,
                        "impact_" + ("up" if up == "True" else "down"),
                        "interface_to_" + metric,
                        end - published,
                        i,
                    )
for r in records(root / "cold"):
    if r.get("case") == "cold":
        for key in ["fib_us", "checked_us", "losses", "recoveries"]:
            emit("B", 10000, "cold", key, r[key], 1)
assert len(metrics["B", 10000, "cold", "fib_us"]) == 20
for row in (root / "memory").read_text().splitlines():
    if row.startswith("MEM,"):
        _, n, i, op, width, count, ns = row.split(",")
        if width == "1":
            assert count == width
            emit("T30", int(n), op, "decision_ns", int(ns), int(i))
for i in range(6):
    times = {}
    for line in (root / f"scale-{i}").read_text().splitlines():
        if line.startswith("T28 "):
            _, k, v = line.split()
            times[k] = int(v)
        if line.startswith(("add ns=", "modify ns=", "delete ns=")):
            emit(
                "T29",
                10000,
                line.split()[0],
                "calculate_compare_ns",
                times["calculate"] + times["compare"],
                i,
            )
w = table("timing.csv", "tag size case metric samples p50 p95 p99 max")
for key, values in sorted(metrics.items()):
    v = sorted(values)
    assert len(v) >= 5, (key, v)
    w.writerow(
        [*key, len(v), *(v[math.ceil(len(v) * q) - 1] for q in (0.5, 0.95, 0.99, 1))]
    )
