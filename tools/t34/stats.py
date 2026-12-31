"""Retain per-round medians, paired direction and medians across trials."""
from collections import defaultdict
from pathlib import Path
import json
from statistics import median
import sys

samples = defaultdict(lambda: defaultdict(list))


def records():
    for group, path in enumerate(sys.argv[1:]):
        for line in Path(path).read_text().splitlines():
            if line.startswith("DATA "):
                row = json.loads(line[5:])
                if "affinity" not in row:
                    yield group, row


for group, row in records():
    side, n, trial, kind = (row[k] for k in ("side", "n", "trial", "kind"))

    def record(label, value):
        samples[f"{n} {label}"][side, group, trial].append(value)

    if kind == "boot":
        for milestone in ("running", "listening", "interface", "rib", "fib"):
            record(milestone + " ms", row[milestone + "_us"] / 1000)
        for key in ("Rss", "Pss", "idle"):
            record(key, row[key])
    elif kind in ("delete", "add", "modify"):
        for key in ("fib", "confirmed"):
            record(kind + " " + key + " ms", row[key] / 1e6)
    elif kind == "mix":
        assert len(row["rows"]) == 32
        for first, total, *rest in row["rows"]:
            assert rest[-2:] == [40, n]
            record("first ms", first / 1e6)
            record("total ms", total / 1e6)
        record("requests/s", row["rate"])
    elif kind in ("P6-del", "P6-add", "P6-mod"):
        record(kind + " visible ms", row["visible"] / 1e6)
        record(kind + " commit ms", row["commit"] / 1e6)
        record(kind + " after commit ms", (row["visible"] - row["commit"]) / 1e6)
    elif kind == "P9":
        record("disconnect ms", row["release"] / 1e6)
    elif kind == "writers":
        assert len(row["readers"]) == 4 and all(ok for ok, failed in row["readers"])

print("|指标|A|B|变化|不利超 10% 轮数|")
print("|---|---:|---:|---:|---:|")
for key, pairs in samples.items():
    groups = range(len(sys.argv) - 1)
    assert set(pairs) == {(s, g, i) for s in "AB" for g in groups for i in range(6)}
    a, b = [[median(pairs[s, g, i]) for g in groups for i in range(1, 6)] for s in "AB"]
    delta = (median(b) / median(a) - 1) * 100
    bad = sum(y < x * .9 if key.endswith("/s") else y > x * 1.1 for x, y in zip(a, b))
    print(f"|{key}|{median(a):.5g}|{median(b):.5g}|{delta:+.1f}%|{bad}|")
    print(key, a, b, file=sys.stderr)
assert len(samples) == 35, len(samples)
