"""Recompute trial medians and compare RS-T6.2 variants by workload."""
from pathlib import Path
import csv
import statistics
import sys
from collections import defaultdict


def group(row):
    return tuple(row[k] for k in ("case", "n", "batch", "subs"))


def read(path):
    with path.open() as f:
        return list(csv.DictReader(f))


def require(ok, message):
    if not ok:
        raise ValueError(message)


def checked(folder):
    result = {}
    for variant in ("standard", "diagnostic"):
        groups = defaultdict(list)
        for row in read(folder / f"{variant}.csv"):
            groups[group(row)].append(row)
            require((variant == "diagnostic") == ("hash" in row), variant)
            require(int(row["samples"]) == (int(row["n"]) - 1) // int(row["batch"]) + 1, row)
            ranks = [int(row[k]) for k in ("p50", "p95", "p99", "p999", "max")]
            require(sorted(ranks) == ranks, row)
        summary = read(folder / f"{variant}-median.csv")
        require(len(summary) == len(groups) > 0, folder)
        require({group(r) for r in summary} == groups.keys(), "missing or duplicated summary")
        for row in summary:
            key = group(row)
            samples = groups[key]
            first = 0 if variant == "standard" else 1
            require([int(r["trial"]) for r in samples] == list(range(first, first + len(samples))), key)
            trials = [r for r in samples if int(r["trial"])]
            if variant == "diagnostic":
                for r in trials:
                    expected = int(r["samples"]) * int(r["subs"])
                    require(int(r["records"]) == int(r["notify"]) == expected, r)
                    if r["case"] in ("P1", "P2", "P3", "P4", "P5", "P6"):
                        require(int(r["inserted"]) == int(r["delivered"]), r)
            if variant == "standard":
                require(len(trials) >= 3, key)
            for field, value in row.items():
                if field != "case" and value:
                    require(float(value) == statistics.median(float(r[field]) for r in trials), (key, field))
            if variant == "standard":
                result[key] = {k: v for k, v in row.items() if v}
                rates = [float(r["writes_s"]) for r in trials]
                result[key].update(min_rate=min(rates), max_rate=max(rates))
            else:
                for k in ("hash", "clone", "inserted", "growths", "wait_ns", "held_ns", "publish_ns",
                          "records", "notify"):
                    result[key][k] = row[k]
                if "ack_tail_ns" in row:
                    result[key]["ack_tail_ns"] = row["ack_tail_ns"]
        require(groups.keys() == result.keys(), variant)
    return result


def select(folder, suffix):
    data = checked(folder)
    if suffix is None:
        return data
    return {(p.split("-")[0], *rest): row for (p, *rest), row in data.items()
            if p.partition("-")[2] == suffix}


def compare(left, right, base=None, candidate=None):
    a, b = select(left, base), select(right, candidate)
    require(a and a.keys() == b.keys(), "different matrices")
    rows = []
    for key, old in a.items():
        new = b[key]
        row = {k: old[k] for k in ("case", "n", "batch", "subs")}
        row["candidate"] = new["case"]
        for k in old.keys() - row.keys():
            row["before_" + k] = old[k]
            row["after_" + k] = new[k]
        row["speedup"] = float(new["writes_s"]) / float(old["writes_s"])
        row["delta_kib"] = float(new["peak_kib"]) - float(old["peak_kib"])
        rows.append(row)
    writer = csv.DictWriter(sys.stdout, sorted(set().union(*(r.keys() for r in rows))), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    compare(Path(sys.argv[1]), Path(sys.argv[2]), *sys.argv[3:])
