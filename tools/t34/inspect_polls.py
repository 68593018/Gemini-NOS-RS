"""Compare status observation cost under load, with C as A/A control."""
import json
from statistics import median
import sys

with open(sys.argv[1]) as log:
    rows = [json.loads(line[5:]) for line in log if line.startswith("DATA ")]
for side in "ABC":
    samples = [r for r in rows if r.get("side") == side and r["trial"] and r["kind"] == "P6-add"]
    assert len(samples) == 120
    print(side, "median of round medians ms",
          median(median(r["visible"] for r in samples if r["trial"] == i)
                 for i in range(1, 13)) / 1e6)
    for count in (0, 1, 2):
        selected = [r for r in samples if count == 0 or min(len(r["polls"]), 2) == count]
        if selected:
            values = [[r["visible"], r["commit"], sum(r["polls"]),
                       r["visible"] - r["commit"] - sum(r["polls"])] for r in selected]
            print(["all", "one", "multiple"][count], len(selected),
                  "visible commit status other ms", *[median(c) / 1e6 for c in zip(*values)])
