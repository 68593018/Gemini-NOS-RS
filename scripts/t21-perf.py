"""Release matrix. Invoke after t21-build.py. Optional T20 control paths for regression."""
import csv
import json
import resource
import subprocess as sp
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median
from time import monotonic

out = Path(sys.argv[1])
out.mkdir(exist_ok=True, parents=True)
raw = out / "raw.csv"


def run(writer, trial, width, n, mode, dist, binary=None):
    binary = binary or ("target/t21-profile" if width == "load" else "target/t21-measure")
    args = [width, n, mode, dist] if width != "control" else ["random", n, dist]
    start = resource.getrusage(resource.RUSAGE_CHILDREN)
    t = monotonic()
    data = sp.check_output([binary, *map(str, args)], text=True, timeout=180)
    wall = monotonic()-t
    end = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = end.ru_utime + end.ru_stime - start.ru_utime - start.ru_stime
    for line in data.splitlines():
        if width == "control":
            row = json.loads(line)
            fields = [row["op"], row["count"], row["ns"], row["total_ns"]]
        else:
            fields = line.split(",")
        writer.writerow([trial, width, n, mode, dist, round(wall, 6), round(cpu, 6), *fields])


def collect():
    with raw.open("w") as f:
        writer = csv.writer(f, lineterminator="\n")
        for trial in range(4):
            for width in (32, 128):
                for n in (1000, 10000, 100000, 1000000):
                    print(trial, width, n, flush=True)
                    modes = ["hash", "tree", "trie", "prefix"]
                    if n == 1000000:
                        modes.extend(["ord-tree", "ord-trie", "generic", "batch-hash"])
                    for mode in modes[trial:]+modes[:trial]:
                        run(writer, trial, width, n, mode, "random")
                    if n == 100000:
                        for dist in ("shared", "mixed"):
                            run(writer, trial, width, n, "prefix", dist)
                    f.flush()
            for readers in (1, 4, 8):
                cases = ["lpm"]
                if readers == 4:
                    cases += ["sub", "page64", "page256", "page1024", "sub64", "sub256", "sub1024"]
                for case in cases[::(-1 if trial % 2 else 1)]:
                    run(writer, trial, "load", readers, case, "shared")
            if len(sys.argv) == 4:
                for dist in ("hash", "tree"):
                    for v in ("AB" if not trial else "ABBA" if trial%2 else "BAAB"):
                        run(writer, trial, "control", 100000, v, dist, sys.argv[2+(v=="B")])


def summarize():
    groups = defaultdict(list)
    for trial, w, n, mode, dist, wall, cpu, op, *values in csv.reader(raw.open()):
        if int(trial):
            groups[w,n,mode,dist,op].append([*map(float,values),100*float(cpu)/float(wall)])
    with (out/"median.csv").open("w") as f:
        writer = csv.writer(f, lineterminator="\n")
        for key, samples in sorted(groups.items()):
            assert len(samples) == (6 if key[0]=="control" else 3), key
            writer.writerow([*key, *(round(median(v),3) for v in zip(*samples))])


if sys.argv[-1] != "--summary":
    collect()
summarize()
