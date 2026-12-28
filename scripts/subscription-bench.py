"""RS-T6.2 process-isolated release matrix. Trials 1..N exclude warmup 0."""
import argparse
import csv
import json
from pathlib import Path
import statistics
import subprocess
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("src", type=Path)
parser.add_argument("out", type=Path)
parser.add_argument("--scenarios", default="P1,P2,P3,P4,P5,P6,P9")
parser.add_argument("--sizes", default="100000,1000000")
parser.add_argument("--batches", default="1,64,256")
parser.add_argument("--repeat", type=int, default=3)
parser.add_argument("--diagnostic-repeat", type=int, default=1)
args = parser.parse_args()
slots = dict(P1=0, P2=1, P3=4, P4=16, P5=4, P6=16, P7=1, P8=4, P9=4)


def save(name, rows):
    fields = list(dict.fromkeys(k for row in rows for k in row))
    with (args.out / name).open("w", newline="") as f:
        writer = csv.DictWriter(f, fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def matrix():
    for n in map(int, args.sizes.split(",")):
        for p in args.scenarios.split(","):
            for b in map(int, args.batches.split(",")):
                yield dict(case=p, n=n, batch=b, subs=slots[p.split("-")[0]])


cases = list(matrix())
if min(args.repeat, args.diagnostic_repeat) < 1:
    parser.error("positive trial counts required")
for variant, rounds in (("standard", args.repeat), ("diagnostic", args.diagnostic_repeat)):
    trials, medians = [], []
    for i, case in enumerate(cases, 1):
        start = time.monotonic()
        samples = []
        for trial in range(0 if variant == "standard" else 1, rounds + 1):
            command = [args.src / variant, *map(str, case.values())]
            data = json.loads(subprocess.check_output(command, text=True, timeout=180))
            if ("hash" in data) != (variant == "diagnostic"):
                raise ValueError("unexpected instrumentation")
            trials.append(case | {"trial": trial} | data)
            if trial:
                samples.append(data)
        medians.append(case | {k: statistics.median(s[k] for s in samples) for k in samples[0]})
        save(variant + ".csv", trials)
        save(variant + "-median.csv", medians)
        print(variant, i, "/", len(cases), *case.values(), round(time.monotonic()-start, 3), flush=True)
    print(variant, "complete", len(trials), "rows", flush=True)
