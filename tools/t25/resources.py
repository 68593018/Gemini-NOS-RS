"""Check the two timed runs and summarize writer contention and consumer latency."""
import ast
import csv
import re
import statistics
import sys
from pathlib import Path

root = Path(sys.argv[1])


def stats(path, labels, data):
    with path.open("w") as f:
        out = csv.writer(f, lineterminator="\n")
        out.writerow(labels.split())
        for group, rows in data.items():
            assert len(rows) == 3
            for stat in min, statistics.median, max:
                out.writerow([group, stat.__name__, *map(stat, zip(*rows))])


ticks = int((root/"clk-tck").read_text())
for mode in ("current", "multi"):
    raw = (root/(mode+".log")).read_text()
    pattern = (r"seconds=([\d.]+) Rss:\s+(\d+) kB Pss:\s+(\d+) kB "
               r"user_ticks=(\d+) sys_ticks=(\d+) threads=(\d+) fd=(\d+) live=(\d+)")
    samples = [[float(t), *map(int, ns)] for t, *ns in re.findall(pattern, raw)]
    assert len(samples) >= 40
    end = samples[-1]
    assert end[0] >= 600 and end[-1] == 0 and end[5:7] == samples[0][5:7]
    assert max(row[-1] for row in samples) == 12
    versions = re.findall(r"version=(\d+) converged=true", raw)
    assert len(versions) == 4 and len(set(versions)) == 1
    counts = re.search(r"commits=(\d+) conflicts=(\d+) idempotent=(\d+) rejected=(\d+)", raw)
    assert len(set(counts.groups())) == 1 and int(counts[1])+1 == int(versions[0])
    cpu = 100*(end[3]+end[4])/ticks/end[0]
    print(mode, "samples", len(samples), "cpu_pct", round(cpu, 1), "end", end)
    for idx, label in [(1,"rss"),(2,"pss"),(5,"threads"),(6,"fd"),(7,"live")]:
        vals = [s[idx] for s in samples[1:]]
        print(label, min(vals), max(vals))

for base in [root, root/"x86_64", root/"arm64"]:
    if not (base/"latency.csv").exists():
        continue
    with (base/"latency.csv").open() as f:
        records = [list(map(int, r[2:])) for r in csv.reader(f) if r[1] != "0"]
    stats(base/"latency-summary.csv", "mode stat samples p50 p95 p99 p999 max", {"parked": records})

blocked = {}
for line in (root/"perf.log").read_text().splitlines():
    if line.startswith("BLOCK,"):
        _, r, n, data = line.split(",", 3)
        if r == "0":
            continue
        samples = ast.literal_eval(data)
        assert len(samples) == 10
        latency, wait = zip(*samples)
        blocked.setdefault(n, []).append([statistics.median(latency), max(latency),
                                           statistics.median(wait), max(wait)])
assert len(blocked) == 4
stats(root/"block-summary.csv", "n stat p50_commit max_commit p50_wait max_wait", blocked)
