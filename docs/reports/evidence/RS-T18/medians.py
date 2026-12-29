"""Summarize the retained alternating measurements in this directory."""
from collections import defaultdict
from pathlib import Path
import json
import sys
from statistics import median

samples = defaultdict(lambda: [[], []])
for name in sys.argv[1:] or ["memory", "product", "cycles-idle"]:
    for line in Path(__file__).with_name(name+".log").read_text().splitlines():
        if line.startswith("release "):
            side = int("/tmp/full/" in line)
        if not line.startswith("DATA "):
            continue
        row = json.loads(line[5:])
        if "case" not in row:
            continue
        case = row["case"]
        label = (case, row.get("n", row.get("mode")))
        if "rate_s" in row and "op" in row:
            samples[label+(row["op"],)][side].append(row["rate_s"])
        if case == "route":
            for field in ("build", "withdraw", "restore"):
                samples[label+(field,)][side].append(row[field])
        if "ms" in row:
            samples[label+("ms",)][side].append(row["ms"])
            if "batch_ms" in row:
                samples[label+("batch_ms",)][side].append(row["batch_ms"])
        if case.startswith("show "):
            samples[label+("us",)][side].extend(sample[0]/1000 for sample in row["samples"])
        if case in ("cycle", "startup"):
            for key in ("listening_us", "fib_us", "Rss", "Pss", "fd", "threads", "tasks"):
                if key in row:
                    samples[label+(key,)][side].append(row[key])
for key, (before, after) in samples.items():
    assert len(before) == len(after)
    a, b = median(before), median(after)
    print(*key, len(before), round(a, 2), round(b, 2), round(100*(b/a-1), 1))
