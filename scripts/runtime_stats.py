"""Build the RS-T15.1 CSVs from retained measurements (nearest rank)."""
import csv
import json
import math
import statistics as stats
import sys
from pathlib import Path

root = Path(sys.argv[1])


def load(name):
    lines = (root/name).read_text().splitlines()
    assert not any("Traceback" in line for line in lines)
    return [json.loads(line[5:]) for line in lines if line.startswith("DATA ")]


def ranks(samples):
    ordered = sorted(samples)
    return [round(ordered[math.ceil(len(samples)*q/100)-1], 4) for q in (50, 95, 99)]


def save(name, header, rows):
    with (root/name).open("w") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(header.split())
        writer.writerows(rows)


cli, changes, idle = [], [], []
for mode in ("current", "1", "2", "4", "auto"):
    data = []
    for trial in range(3):
        sample = load(f"perf-{mode}-{trial}.log")
        assert sample[-1]["case"] == "instances" and sample[-1]["n"] == 3
        assert sum(x.get("case") == "stop" and "remaining_tasks=0" in x["log"]
                   for x in sample) == 4
        data.extend(sample)
    for n in (0, 100, 1000, 10000):
        def rows(case, k=None):
            return [x for x in data if x.get("case") == case and x["n"] == n
                    and (k is None or x["k"] == k)]
        boot = rows("startup")
        assert len(boot) == 3
        idle.append([mode, n, *[stats.median(x[key] for x in boot)
                               for key in ("fib_us", "Rss", "Pss", "threads", "fd")],
                     round(100*sum(x["idle_cpu_s"] for x in boot)/sum(x["idle_s"] for x in boot), 3)])
        if not n:
            continue
        for k in (1, 4, 8, 16):
            calls, cpu = rows("show ip fib", k), rows("cpu", k)
            assert len(calls) == len(cpu) == 3
            values = [s[0]/1e6 for x in calls for s in x["samples"]]
            cli.append([mode, n, k, len(values), round(stats.median(x["rate_s"] for x in calls), 2),
                        *ranks(values), round(stats.median(x["cpu_pct"] for x in cpu), 2),
                        *[stats.median(x["after"][key] for x in cpu)
                          for key in ("Rss", "Pss", "threads", "fd")],
                        stats.median(x["switches"] for x in cpu)])
        for case in ("shutdown", "no shutdown", "delta"):
            values = [x["ms" if case == "delta" else "fib_ms"] for x in rows(case)]
            assert len(values) == (30 if case == "delta" else 9)
            changes.append([mode, n, case, len(values), *ranks(values)])
save("startup.csv", "mode n fib_us rss_KiB pss_KiB threads fd idle_cpu_pct", idle)
save("cli.csv", "mode n k samples qps p50_ms p95_ms p99_ms cpu_pct rss_KiB pss_KiB threads fd switches", cli)
save("mixed.csv", "mode n action samples p50_ms p95_ms p99_ms", changes)
