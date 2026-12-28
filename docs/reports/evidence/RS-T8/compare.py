"""Core benchmark paired rates. Run core-check.py on both directories first."""
import csv
from pathlib import Path
from statistics import median

root = Path(__file__).parent
keys = ["case","n","batch","subs","op"]
def rates(folder):
    items = {}
    with (root/folder/"raw.csv").open() as f:
        for row in csv.DictReader(f):
            if row["trial"] != "0":
                items.setdefault(tuple(row[k] for k in keys), []).append(float(row["rate_s"]))
    return items

old, new = map(rates, ("core-before","core-after"))
assert old.keys() == new.keys()
with (root/"core-pair.csv").open("w") as f:
    w = csv.writer(f,lineterminator="\n")
    w.writerow(keys+["before_min","before_median","before_max","after_min","after_median","after_max","ratio"])
    for key,a in old.items():
        b = new[key]
        assert len(a) == len(b) == 3
        w.writerow([*key,min(a),median(a),max(a),min(b),median(b),max(b),median(b)/median(a) if median(a) else ""])
