"""Collect unrounded Release samples. Trial zero warms caches."""
import csv
from pathlib import Path
import statistics
import subprocess as sp
import sys

out = Path(sys.argv[1])
out.mkdir(exist_ok=True)
with (out/"parallel.log").open("w") as f:
    sp.run(["target/release/parallel", "multi-2"], stdout=f, stderr=sp.STDOUT,
           check=True, timeout=20)
with (out/"compare.csv").open("w") as f:
    writer = csv.writer(f, lineterminator="\n")
    writer.writerow(["mode", "case", "size", "path", "median_ns", "min_ns", "max_ns"])
    for mode in ("current", "multi-2"):
        sample = out/f"{mode}.csv"
        with sample.open("w") as log:
            sp.run(["target/release/compare", mode], stdout=log, check=True, timeout=240)
        groups = {}
        with sample.open() as log:
            for row in csv.DictReader(log):
                key = row["case"], int(row["size"]), row["path"]
                trial = int(row["trial"])
                values = groups.setdefault(key, {})
                assert trial not in values and int(row["checksum"]) > 0
                values[trial] = int(row["ns"])/int(row["ops"])
        assert len(groups) == 15
        for key, samples in sorted(groups.items()):
            assert sorted(samples) == list(range(7))
            samples.pop(0)
            ns = samples.values()
            writer.writerow([mode, *key, round(statistics.median(ns), 3), min(ns), max(ns)])
sp.run(["python3", "-Bu", "tests/bench.py", str(out)], check=True, timeout=1800)
print("PASS performance")
