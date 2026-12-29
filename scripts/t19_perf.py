"""Release driver. A is the archived generic harness. B/C/D use this tree."""
from collections import defaultdict
import json
from pathlib import Path
import resource
from statistics import median
import subprocess as sp
import sys
from time import monotonic


def measure(path, variant, args, trial, output):
    start = resource.getrusage(resource.RUSAGE_CHILDREN)
    t = monotonic()
    result = sp.check_output([path, *map(str, args)], text=True, timeout=120)
    wall = monotonic() - t
    end = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = end.ru_utime + end.ru_stime - start.ru_utime - start.ru_stime
    for line in result.splitlines():
        row = json.loads(line)
        row.update(variant=variant, args=args, trial=trial, process_s=wall,
                   cpu_s=cpu, cpu_pct=100*cpu/wall)
        print(json.dumps(row), file=output, flush=True)


def run(old, new, output, baseline=False):
    bins = dict(A=old/"t19-generic", B=new/"t19-generic",
                C=new/"t19-public", D=new/"t19-public")
    cases = [("read", kind, n, 1, 0)
             for n in (1000, 10000, 100000, 1000000) for kind in ("small", "string")]
    cases.extend(("read", "small", 10000, readers, batch)
                 for readers in (4, 8) for batch in (0, 1, 32))
    cases.extend((mode, subs) for subs in (1, 4, 8)
                 for mode in ("single", "batch", "hot", "overflow", "close"))
    with output.open("w") as out:
        for args in cases:
            print(args, flush=True)
            group = "ABCD" if args[0] == "read" else "ABC"
            if baseline:
                measure(bins["A"], "A", args, 0, out)
                continue
            for trial in range(4):
                order = group[trial:] + group[:trial]
                # Every pair runs in both directions within each measured round.
                for v in order + (order[::-1] if trial else ""):
                    extra = ("clone",) if v == "D" else ()
                    measure(bins[v], v, args+extra, trial, out)


def summarize(output):
    groups = defaultdict(lambda: defaultdict(list))
    for line in output.read_text().splitlines():
        r = json.loads(line)
        if not r["trial"]:
            continue
        args = r["args"]
        if args[-1] == "clone":
            args.pop()
        groups[(*args, r["op"])][r["variant"]].append(r)
    metrics = ["ns_each", "ops_s", "p50", "p95", "p99", "p999", "cpu_pct", "rss_kib", "pss_kib"]
    for key, data in groups.items():
        assert set(data) == set("ABCD" if key[0] == "read" else "ABC")
        assert all(len(rows) == 6 for rows in data.values())
        summary = {v: {k: round(median(r[k] for r in rows), 3) for k in metrics}
                   for v, rows in data.items()}
        ratios = {}
        for a, b in ("AB", "BC", "CD"):
            if b in summary:
                x, y = summary[a]["ns_each"], summary[b]["ns_each"]
                ratios[a+b] = [round(y-x, 3), round(100*(y/x-1), 2),
                               sum(y["ns_each"] > 1.1*x["ns_each"]
                                   for x, y in zip(data[a], data[b]))]
        print(json.dumps(dict(case=key, metrics=summary, deltas=ratios)))


if __name__ == "__main__":
    if sys.argv[1] == "summary":
        summarize(Path(sys.argv[2]))
    else:
        run(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]), sys.argv[1] == "baseline")
