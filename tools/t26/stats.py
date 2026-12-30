"""Per-case median and observed extrema after dropping warmup."""
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median
import sys
out = Path(sys.argv[1])
for src in ("raw", "pair"):
    path = out / (src + ".csv")
    if not path.exists():
        continue
    groups = defaultdict(list)
    for row in csv.reader(path.open()):
        if src == "pair":
            row = row[1:]
            cut = 2
        else:
            cut = 8 if row[0] == "BENCH" else 2
        groups[tuple(row[:cut])].append(list(map(int, row[cut:])))
    with (out / (src + "-summary.csv")).open("w") as f:
        writer = csv.writer(f, lineterminator="\n")
        for key, rows in sorted(groups.items()):
            assert len(rows) == 4, (key, len(rows))
            for label, fn in (("median", median), ("min", min), ("max", max)):
                writer.writerow([*key, label, *map(fn, zip(*rows[1:], strict=True))])
