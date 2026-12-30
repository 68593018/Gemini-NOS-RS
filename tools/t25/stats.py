"""Summarize warm round 0 and measured rounds 1..3 separately."""
import csv
import statistics
import sys
from pathlib import Path
from collections import defaultdict

root = Path(sys.argv[1])
def summary(name, offset, labels):
    data = defaultdict(dict)
    for row in csv.reader((root / (name + ".csv")).open()):
        if row[0] == "SUB":
            row.pop(0)
        r = int(row[0])
        group = tuple(row[1:offset])
        assert r not in data[group]
        data[group][r] = list(map(int, row[offset:]))
    with (root / (name + "-summary.csv")).open("w") as f:
        out = csv.writer(f, lineterminator="\n")
        out.writerow(labels.split())
        for group, rounds in data.items():
            assert sorted(rounds) == [0, 1, 2, 3]
            for stat in (min, statistics.median, max):
                out.writerow([*group, stat.__name__, *map(stat, zip(*(rounds[i] for i in (1,2,3))))])
    return len(data)

assert summary("perf", 7, "table n k subscribers mode capacity stat reps commits_s p50 p95 p99 p999 max wait hold register take lag read scan batches keys overflow rss pss ticks threads fd tasks elapsed") == 85
assert summary("memory", 4, "kind subscribers cap stat rss0 pss0 idleR idleP fullR fullP endR endP") == 10
if (root / "pair.csv").exists():
    assert summary("pair", 3, "revision op stat ns") == 17
if (root / "isolated.csv").exists():
    assert summary("isolated", 3, "revision op stat ns") == 3
