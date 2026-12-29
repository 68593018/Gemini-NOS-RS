"""Paired 1 warm-up + 6 trials. Run from prototypes/rs-t17 after release build."""
import csv
import os
from pathlib import Path
import statistics
import subprocess as sp
import sys
import time

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
groups = {}
with (out/"bench.log").open("w") as log:
    for trial in range(7):
        for mode in ("current", "multi-2"):
            print(mode, trial, flush=True)
            t = time.monotonic()
            p = sp.run(["target/release/lab-measure", mode, str(trial)],
                       capture_output=True, text=True, timeout=180)
            print(mode, trial, "wall_s", time.monotonic()-t, "load", os.getloadavg(),
                  p.stdout, p.stderr, file=log, sep="\n", flush=True)
            assert p.returncode == 0 and "remaining=0" in p.stderr, p.stderr
            pair = {}
            checksums = {}
            for row in p.stdout.splitlines():
                op, public, size, n, ns, *extra = row.split()
                if op == "get":
                    assert checksums.setdefault(size, extra) == extra
                key = mode, op, int(size)
                pair.setdefault(key, {})[public] = int(ns)/int(n)
            assert len(pair) == 17
            if trial:
                for key, values in pair.items():
                    groups.setdefault(key, []).append((values["false"], values["true"]))
with (out/"bench.csv").open("w") as dst:
    writer = csv.writer(dst, lineterminator="\n")
    writer.writerow(["mode","case","scale","A_median_ns","B_median_ns","B_over_A_paired_median",
                     "min_ratio","max_ratio","slower_pairs","pairs"])
    for key, rows in sorted(groups.items()):
        ratios = [b/a for a,b in rows]
        writer.writerow([*key, *[round(statistics.median(x), 4) for x in zip(*rows)],
                         *[round(f(ratios), 4) for f in (statistics.median,min,max)],
                         sum(r>1 for r in ratios),len(rows)])
