"""Long-form CSV from raw logs. Keep trial zero in raw only."""

import csv
import json
import math
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path
from statistics import median

root = Path(sys.argv[1])
groups = defaultdict(list)
rounds = defaultdict(set)


def add(group, name, value, unit="ns"):
    key = (group, name, unit)
    groups[key].append(value)
    rounds[key].add(trial)


def records(path):
    with path.open() as src:
        for line in src:
            if line.startswith("DATA "):
                yield json.loads(line[5:])


def percentile(v, p):
    return v[math.ceil(len(v) * p) - 1]


def process_linux(path):
    global trial
    assert "Traceback" not in path.read_text(), path
    for r in records(path):
        if not r.get("trial"):
            continue
        trial = r["trial"]
        kind = r["kind"]
        group = path.name + "/" + r.get("side", r.get("mode", "")) + "/" + kind
        for name in (
            "commit",
            "rib",
            "fib",
            "confirmed",
            "interface",
            "submit",
            "rejected",
            "kernel",
            "kernel_ns",
            "wall",
            "elapsed",
            "edit_check",
            "cli",
            "visible",
            "stop",
            "release",
        ):
            if name in r:
                add(group, name, r[name])
        for name in ("workers", "tasks", "switches", "version"):
            if name in r:
                add(group, name, r[name], "count")
        for name in ("listening_us", "running_us", "interface_us", "rib_us", "fib_us"):
            if name in r:
                add(group, name, r[name], "us")
        for name in ("rate", "cpu", "peak", "rss", "pss"):
            if name in r:
                add(
                    group, name, r[name], {"rate": "req/s", "cpu": "%"}.get(name, "KiB")
                )
        if "after" in r:
            for name in ("Pss", "Rss", "hwm", "threads", "fd"):
                add(
                    group,
                    name,
                    r["after"][name],
                    "count" if name in ("threads", "fd") else "KiB",
                )
            add(group, "sched_wait", r["after"]["wait_ns"] - r["before"]["wait_ns"])
        if r.get("worker_ns"):
            add(group, "worker_cores", sum(r["worker_ns"]) / r["wall"], "cores")
        if "polls" in r:
            add(group, "polls", len(r["polls"]), "count")
            add(group, "status", sum(r["polls"]))
            add(group, "residual", r["visible"] - r["commit"] - sum(r["polls"]))
        for row in r.get("rows", []):
            for i, name in enumerate(["first", "total", "query", "execute", "pages"]):
                add(group, name, row[i], "count" if i == 4 else "ns")
        if batch := re.fullmatch(r"(del|add|mod)(\d+)", kind):
            add(group, "commit_to_fib_rate", int(batch[2]) * 1e9 / r["fib"], "routes/s")
            add(
                group,
                "edit_check_rate",
                int(batch[2]) * 1e9 / r["edit_check"],
                "routes/s",
            )
        if r.get("tag") == "T" and "events" in r:
            ev = defaultdict(list)
            for name, v in r["events"]:
                ev[name].append(v)
            for name in (
                "ack",
                "lookup",
                "diff",
                "fib_publish",
                "commit",
                "fw_writes",
                "fib_ops",
                "rib_scan",
                "overflow",
                "keys",
            ):
                add(
                    group,
                    "trace_" + name,
                    sum(ev[name]),
                    "count"
                    if name in ("fw_writes", "fib_ops", "rib_scan", "overflow", "keys")
                    else "ns",
                )
            for k in ("rib", "fib"):
                add(group, k + "_publications", len(ev[k]), "count")
            if sum(ev["ack"]):
                add(
                    group,
                    "ack_rate",
                    1e9 * sum(ev["fw_writes"]) / sum(ev["ack"]),
                    "ops/s",
                )
                add(
                    group,
                    "ack_share",
                    100 * sum(ev["ack"]) / (r["fib"] if "fib" in r else r["visible"]),
                    "%",
                )
            for a, b in [
                ("committed", "refresh"),
                ("refresh", "issued"),
                ("issued", "rib"),
                ("issued", "sensed"),
                ("committed", "fib"),
            ]:
                if ev[a] and ev[b]:
                    add(group, a + "_to_" + b, ev[b][-1] - ev[a][0])
    for line in path.read_text().splitlines():
        if line.startswith("DATA "):
            trial = json.loads(line[5:]).get("trial", 0)
        elif line.startswith("PAGE33 ") and trial:
            for k, val in zip(
                ("guard", "read", "format"), line.split()[1:], strict=True
            ):
                add(path.name + "/page", k, int(val))


def memory():
    global trial
    for trial in range(1, 6):
        for n in (1000, 10000, 100000, 1000000):

            def data(kind):
                return (
                    (root / "memory" / f"{kind}-{n}-{trial}").read_text().splitlines()
                )

            group = f"core/{n}"
            for line in data("core"):
                if line.startswith("reads "):
                    continue
                k, raw = line.split(",", 1)
                values = json.loads(raw)
                for v in values:
                    add(group, k, v)
                add(group, k + "_rate", len(values) * 1e9 / sum(values), "calls/s")
            for line in data("index"):
                k, value = line.split(",")
                if k in (
                    "descendants",
                    "descendants_writer",
                    "bounded_writer",
                    "resync_writer",
                ):
                    add(group, k, int(value))
            for line in data("p5"):
                item = json.loads(line)
                if item.get("op") == "write":
                    add(group, "P5_write", item["rate_s"], "rows/s")
            for line in data("hist"):
                op, v, reps = line.split(",")
                for _ in range(int(reps)):
                    add(group, "P5_" + op + "_latency", int(v))
            if n >= 10000:
                lines = data("route")
                assert lines[-1] == f"PASS scale {n}"
                for line in lines:
                    if hit := re.match(r"(\w+) ns=(\d+)", line):
                        add("memory/" + str(n), hit[1], int(hit[2]))


def stability():
    global trial
    for mode in ("current", "2"):
        path = root / ("soak-" + mode)
        rows = list(records(path))
        restart = [r for r in rows if r.get("case") == "restart"]
        assert [r["cycle"] for r in restart] == list(range(1, 51))
        end = rows[-1]
        assert end["case"] == "finish" and end["seconds"] >= 1800 and not end["live"]
        assert path.read_text().count("r1 stopped SIGTERM") == 51
        samples = [r for r in rows if r.get("case") == "sample"]
        print(mode, end, "restart fd", Counter(r["fd"] for r in restart))
        for k in ("Rss", "Pss", "fd", "threads", "cpu_s"):
            v = [r[k] for r in samples]
            q = len(v) // 4
            print(
                k,
                min(v),
                max(v),
                [median(v[i * q : (i + 1) * q]) for i in range(4)],
                "last",
                v[-1],
            )
        print(samples[-1]["status"])


if __name__ == "__main__":
    for part in sys.argv[2:]:
        if part == "linux":
            for path in sorted((root / "linux").iterdir()):
                process_linux(path)
            process_linux(root / "aba")
            process_linux(root / "diagnostic")
        elif part == "memory":
            memory()
        elif part == "soak":
            stability()
        else:
            process_linux(root / part)
    if groups:
        out = csv.writer(sys.stdout, lineterminator="\n")
        out.writerow("case metric unit rounds n p50 p95 p99 p999 max".split())
        for key, values in sorted(groups.items()):
            v = sorted(values)
            out.writerow(
                [
                    *key,
                    len(rounds[key]),
                    len(v),
                    median(v),
                    percentile(v, 0.95),
                    percentile(v, 0.99),
                    percentile(v, 0.999) if len(v) >= 1000 else "",
                    v[-1],
                ]
            )
