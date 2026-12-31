"""Peak windows, parse and A/B/A round summaries."""

import csv
import sys
from statistics import median

from stats import percentile, records, root

out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow(["case", "unit", "count", "median", "p95", "p99", "max"])


def report(name, unit, values):
    v = sorted(values)
    out.writerow(
        [name, unit, len(v), median(v), percentile(v, 0.95), percentile(v, 0.99), v[-1]]
    )


for n in (1000, 10000):
    stages = [r for r in records(root / "parse") if r.get("trial") and r["n"] == n]
    assert len(stages) == 5
    for i, key in enumerate(["parse", "validate", "dispatch"]):
        report(f"{n}/{key}", "ns", [s[i] for r in stages for s in r["samples"]])
windows = [r for r in records(root / "peaks") if r.get("trial") and "points" in r]
for kind in ("startup", "four", "updates", "remove", "install", "mixed"):
    data = [r["points"] for r in windows if r["kind"] == kind]
    assert len(data) == 5
    for key in ("Rss", "Pss", "fd", "threads"):
        report(
            f"{kind}/{key}",
            "KiB" if key in ("Rss", "Pss") else "count",
            [max(v[key] for _, v in series) for series in data],
        )
    report(
        f"{kind}/cpu",
        "%",
        [
            max(
                100 * (b["scheduled_ns"] - a["scheduled_ns"]) / (tb - ta)
                for (ta, a), (tb, b) in zip(series, series[1:])
            )
            for series in data
        ],
    )
for side in "ABC":
    rows = [
        r
        for r in records(root / "aba")
        if r.get("side") == side and r["trial"] and r["kind"] == "P6-add"
    ]
    assert len(rows) == 50
    for trial in range(1, 6):
        report(
            f"{side}/{trial}", "ns", [r["visible"] for r in rows if r["trial"] == trial]
        )
    report(
        side + "/round",
        "ns",
        [median(r["visible"] for r in rows if r["trial"] == t) for t in range(1, 6)],
    )
