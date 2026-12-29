from collections import defaultdict
import json
from pathlib import Path
from statistics import median, quantiles

for name in ["memory-repeat", "interface-repeat", "product"]:
    data = defaultdict(list)
    for line in Path(__file__).with_name(name+".log").read_text().splitlines():
        if line.startswith("release "):
            side = "before" if "t16" in line else "after"
        if not line.startswith("DATA "):
            continue
        row = json.loads(line[5:])
        if row["case"] in ("addr", "flush", "up"):
            data[row["case"], side].append(row["ms"])
        if row["case"] == "P5-read" and row.get("op") == "write":
            data[row["n"], side].append(row["rate_s"])
        if row["case"] == "startup":
            data[row["n"], side].append(row["fib_us"]/1000)
    print(name, "min q25 median q75 max")
    for key, values in data.items():
        print(*key, *[round(x, 2) for x in (min(values), *quantiles(values, method="inclusive"), max(values))])

import re
for name in ["product", "interface-repeat"]:
    data = defaultdict(list)
    for line in Path(__file__).with_name(name+".log").read_text().splitlines():
        if line.startswith("release "):
            side = "before" if "t16" in line else "after"
            previous = 0
        if not line.startswith("DATA "):
            continue
        row = json.loads(line[5:])
        if row["case"] in ("addr", "flush", "up", "down"):
            count = int(re.search(r"recoveries=(\d+)", row["status"])[1])
            data[row["case"], side, count > previous].append(row["ms"])
            previous = count
    print(name, "recovered count median_ms")
    for key, values in sorted(data.items()):
        print(*key, len(values), round(median(values), 2))
