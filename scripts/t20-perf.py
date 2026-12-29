"""Use the T19 subprocess sampler. Trial 0 warms each case before mirrored rounds."""
from collections import defaultdict
import json
from pathlib import Path
from statistics import median
import sys

sys.dont_write_bytecode = True
from t19_perf import measure

out = Path(sys.argv[1])
old = Path(sys.argv[2]) / "t19-generic"
new = Path("target/release/examples/t19-generic")
scales = [1000, 10000, 100000, 1000000]


def pairs(variants):
    for trial in range(4):
        i = trial % len(variants)
        order = variants[i:] + variants[:i]
        for v in order + (order[::-1] if trial else []):
            yield trial, v


def run():
    with (out/"historical.jsonl").open("w") as f:
        for case in [("read", "small", n, 1, 0) for n in scales] + [
                ("read", "small", 10000, 4, 1), ("read", "small", 10000, 4, 32),
                ("batch", 4), ("overflow", 4), ("single", 1)]:
            for trial, v in pairs(["A", "B"]):
                measure(old if v == "A" else new, v, case, trial, f)
    with (out/"perf.jsonl").open("w") as f:
        def case(name, n, variants, profile=False):
            print(name, n, flush=True)
            binary = "target/t20-profile" if profile else "target/t20-measure"
            for trial, v in pairs(variants):
                measure(binary, v, [name, n, v], trial, f)
        for n in scales:
            for mode in ["seq", "random"]:
                case(mode, n, ["hash", "tree"])
            case("ordered", n, ["native", "public"])
            case("read", n, ["generic", "borrow", "clone"])
        case("large", 100000, ["generic", "borrow", "clone"])
        for mode in ["current", "multi"]:
            case(mode, 1, ["point", "page64", "page1024"], True)
            case(mode, 4, ["point", "page64", "page1024", "sub"], True)


def summarize(name):
    groups = defaultdict(list)
    for line in (out/(name+".jsonl")).read_text().splitlines():
        r = json.loads(line)
        args = r["args"] if name == "historical" else r["args"][:2]
        groups[(*args, r["variant"], r["op"])].append(r)
    with (out/(name+"-summary.jsonl")).open("w") as f:
        for k, rows in groups.items():
            assert [s["trial"] for s in rows] == [0, 1, 1, 2, 2, 3, 3], k
            values = {m: round(median(r[m] for r in rows[1:]), 3) for m in rows[0]
                      if isinstance(rows[0][m], (int, float)) and m != "trial"}
            print(json.dumps(dict(case=k, **values)), file=f)


if len(sys.argv) == 3:
    run()
for name in ("historical", "perf"):
    summarize(name)
