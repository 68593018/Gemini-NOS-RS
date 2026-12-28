"""Recheck archived raw trials, medians, latency ranks and P8 progress independently."""
from collections import defaultdict
from pathlib import Path
import argparse
import csv
import gzip
import math
from statistics import median

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("path", type=Path)
parser.add_argument("--soak", type=Path)
parser.add_argument("--repeat", type=int, default=3)
args = parser.parse_args()


def check(condition, context):
    if not condition:
        raise ValueError(context)


def read(path):
    with path.open() as stream:
        return list(csv.DictReader(stream))


def key(row):
    return tuple(row[k] for k in ("case", "n", "batch", "subs", "op"))


def histogram(path, operations):
    counts = defaultdict(int)
    previous = defaultdict(int)
    with gzip.open(path, "rt") as stream:
        records = csv.reader(stream)
        check(next(records) == ["op", "ns", "frequency"], path)
        for op, ns, freq in records:
            ns, freq = int(ns), int(freq)
            check(ns >= previous[op] and freq > 0, (path, op))
            previous[op] = ns
            row = operations[op]
            total = int(row["samples"])
            for field, permille in (("p50", 500), ("p95", 950), ("p99", 990), ("p999", 999)):
                if counts[op] < (total * permille + 999) // 1000 <= counts[op] + freq:
                    check(ns == int(row[field]), (path, op, field))
            counts[op] += freq
    for op, row in operations.items():
        check(counts[op] == int(row["samples"]), (path, op))
        if counts[op]:
            check(previous[op] == int(row["max"]), (path, op, "max"))


raw = read(args.path / "raw.csv")
summary = read(args.path / "median.csv")
groups = defaultdict(list)
histograms = defaultdict(dict)
for row in raw:
    case, n, batch, subs, op = key(row)
    groups[key(row)].append(row)
    if row["trial"] != "0" and case.startswith(("P5", "P7")):
        name = "-".join((case, n, batch, subs, row["trial"])) + ".csv.gz"
        histograms[name][op] = row
    if op == "write":
        expected = math.ceil(int(n) / int(batch))
        check(int(row["writes"]) == int(row["snapshots"]) == expected, key(row))
        check(int(row["records"]) == int(row["notify"]) ==
              expected * (int(subs) + (case == "P5-sync")), key(row))
    if op in ("consume", "slow", "sink"):
        check(int(row["task_polls"]) == int(row["resumes"]) + int(row["consumers"]), key(row))
        check(int(row["polls"]) == int(row["next_resumes"]) + int(row["sets"]) +
              int(row["overflows"]) + (op == "sink"), key(row))
        if op != "slow":
            check(int(row["overflows"]) == 0, key(row))
        if case.startswith("P2") and op == "consume":
            check(int(row["items"]) == int(row["consumers"]) * int(n), key(row))
    if case.startswith("P6") and op in ("snapshot", "receive", "parallel", "publish", "commit"):
        check(row["model_clones"] == "0", key(row))
check(len(summary) == len(groups) > 0, "summary length")
for row in summary:
    group = groups[key(row)]
    check([int(r["trial"]) for r in group] == list(range(args.repeat + 1)), key(row))
    for field, value in row.items():
        if field in ("p50", "p95", "p99", "p999", "max"):
            check(bool(value) == all(r[field] for r in group[1:]), (key(row), field))
        if value and field not in ("case", "op"):
            check(float(value) == median(float(r[field]) for r in group[1:]), (key(row), field))
print("Verified", len(raw), "raw rows and", len(summary), "medians including trial counts")
for name, operations in histograms.items():
    histogram(args.path / "latency" / name, operations)
print("Verified", len(histograms), "histograms including all reported percentiles")
if args.soak:
    series = [{k: int(v) for k, v in r.items()} for r in read(args.soak / "series.csv")]
    last = series[-1]
    check(last["elapsed_ms"] >= 600000 and last["lag"] == 0 and last["drained_batches"] > 0, last)
    for r in series:
        check(r["churn"] == r["overflows"] == r["recoveries"] == r["commits"] > 0, r)
        check(r["writes"] - r["fast_version"] == r["lag"], r)
    for a, b in zip(series, series[1:]):
        check(all(b[k] > a[k] for k in ("elapsed_ms", "writes", "reads", "fast_version")), b)
    print("Verified mixed load", last)
    for metric in ("rss_kib", "max_cycle_us", "lag"):
        values = [r[metric] for r in series]
        print(metric, "min/median/max", min(values), median(values), max(values),
              "first/last 10 median", median(values[:10]), median(values[-10:]))
