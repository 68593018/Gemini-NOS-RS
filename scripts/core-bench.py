"""Release P1-P7 driver. Run P8 independently with scripts/core-soak.sh."""
import argparse
import csv
import gzip
import json
import os
from pathlib import Path
import shutil
import signal
import statistics
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("out", type=Path, help=argparse.SUPPRESS)
parser.add_argument("bin", type=Path, help=argparse.SUPPRESS)
parser.add_argument("--mode", choices=("quick", "standard"), default="quick")
parser.add_argument("--scenario", help="comma-separated groups or exact cases, e.g. P1,P2-C,P5-sync")
parser.add_argument("--size", type=int, help="keys or configuration items")
parser.add_argument("--batch", type=int, help="batch APIs only")
parser.add_argument("--subscribers", type=int, help="P2, P3-profile/hot, P4, P5-random/hot and P6")
parser.add_argument("--repeat", type=int, help="measured trials in addition to warmup")
parser.add_argument("--profile", action="store_true", help="also instrument lock phases on selected stream workloads")
parser.add_argument("--history", action="store_true", help="also replay and compare the RS-T4 matrix")
args = parser.parse_args()
quick = args.mode == "quick"
trials = args.repeat if args.repeat is not None else (1 if quick else 3)
if trials < 1 or min(x for x in (args.size, args.batch, 1) if x is not None) < 1 or (args.subscribers or 0) < 0:
    parser.error("positive size, batch and repeat, nonnegative subscribers required")
out = args.out.resolve()
wanted = set(args.scenario.split(",")) if args.scenario else set()


def matrix():
    n = args.size or (4096 if quick else 100_000)
    bs = args.batch or 64
    def subs(*values):
        return values if args.subscribers is None else [args.subscribers]
    for length in ([n] if args.size or quick else [10_000, n, 1_000_000]):
        for kind in ("hash", "typed", "single", "batch"):
            yield "P1-" + kind, length, bs if kind == "batch" else 1, 0
    for case in ("P2-A", "P2-B", "P2-C"):
        for size in ([bs] if args.batch or quick else [1, 64, 256]):
            for readers in subs(*([0, 4] if quick else [0, 1, 4, 8, 16])):
                yield case, n, size, readers
    for size in ([bs] if args.batch or quick else [1, 64, 256]):
        for readers in subs(*([4] if quick else [0, 4, 16])):
            yield "P3-profile", n, size, readers
            if readers:
                yield "P3-hot", n, size, readers
        yield "P3-temp", n, size, 0
    for model in ("int", "v4", "v6", "mac", "large"):
        for readers in subs(0, 4):
            yield "P4-" + model, n, bs, readers
    for size in ([bs] if args.batch or quick else [1, 64, 256]):
        yield "P5-read", n, size, 0
        yield "P5-lock", n, size, 0
        for readers in subs(4):
            yield "P5-random", n, size, readers
            yield "P5-hot", n, size, readers
    for size in ([bs] if args.batch or quick else [64, 256]):
        yield "P5-sync", n, size, 0
    for length in ([n] if args.size or quick else [100, 10_000, n]):
        for readers in subs(8):
            yield "P6-config", length, 1, readers
    for kind in ("one", "two", "hot", "slow"):
        yield "P7-" + kind, n, bs, 1
    if not args.batch and not quick:
        yield "P7-two", n, 1, 1


def save(name, rows):
    columns = list(dict.fromkeys(key for row in rows for key in row))
    with (out / name).open("w", newline="") as handle:
        writer = csv.DictWriter(handle, columns, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def run(case, trial):
    mode, length, size, readers = case
    profile = mode in ("P3-profile", "P3-hot", "P5-lock") or (args.profile and mode.startswith(("P2", "P5", "P7")))
    feature = "bench-profile" if profile else "bench-metrics"
    command = [str((args.bin / feature).resolve()), *map(str, case)]
    env = os.environ.copy()
    hist = out / "hist.tmp"
    if trial and mode.startswith(("P5", "P7")):
        env["CORE_HIST"] = str(hist)
    with tempfile.TemporaryFile() as stdout:
        with subprocess.Popen(command, cwd=out, stdout=stdout, env=env) as proc:
            old = signal.signal(signal.SIGALRM, lambda *_: proc.kill())
            signal.alarm(120)
            try:
                _, status, usage = os.wait4(proc.pid, 0)
                proc.returncode = os.waitstatus_to_exitcode(status)
            finally:
                signal.alarm(0)
                signal.signal(signal.SIGALRM, old)
            if proc.returncode:
                raise RuntimeError((case, trial, proc.returncode))
        stdout.seek(0)
        rows = [json.loads(line) for line in stdout]
    high_water = rows.pop()["peak_kib"]
    if not rows or len({r["op"] for r in rows}) != len(rows):
        raise ValueError(case)
    if hist.exists():
        folder = out / "latency"
        folder.mkdir(exist_ok=True)
        dest = folder / ("-".join(map(str, (*case, trial))) + ".csv.gz")
        with hist.open("rb") as src, gzip.open(dest, "wb", compresslevel=1) as dst:
            dst.write(b"op,ns,frequency\n")
            shutil.copyfileobj(src, dst)
        hist.unlink()
    common = dict(case=mode, n=length, batch=size, subs=readers, profile=int(profile), trial=trial,
                  process_cpu_us=round((usage.ru_utime + usage.ru_stime) * 1e6),
                  peak_kib=high_water, wait4_kib=usage.ru_maxrss, voluntary=usage.ru_nvcsw, involuntary=usage.ru_nivcsw)
    return [common | row for row in rows]


def replay():
    result = subprocess.check_output(["./scripts/data-bench.sh"], text=True, timeout=700)
    path = Path(result.splitlines()[0])
    shutil.copytree(path, out / "T4")
    def read(folder):
        with (folder / "median.csv").open() as f:
            return {tuple(row[k] for k in list(row)[:6]): row for row in csv.DictReader(f)}
    base = read(Path("docs/reports/evidence/RS-T4"))
    current = read(path)
    if current.keys() != base.keys():
        raise ValueError("T4 matrix mismatch")
    ratios = []
    for key, row in current.items():
        data = {k: row[k] for k in list(row)[:6]}
        for metric in ("writes_s", "reads_s", "p99_ns", "peak_kib", "cpu_us"):
            data["old_" + metric] = base[key][metric]
            data["new_" + metric] = row[metric]
            data["ratio_" + metric] = float(row[metric]) / float(base[key][metric])
        ratios.append(data)
    save("history.csv", ratios)
    print("T4 replay:", path, len(ratios), flush=True)


cases = [c for c in matrix() if not wanted or wanted.intersection({c[0], c[0][:2]})]
if not cases or wanted - {label for c in cases for label in (c[0], c[0][:2])}:
    parser.error("unknown or incompatible scenario")
if any(m == "P2-C" and k and n < 4 for m, n, _, k in cases):
    parser.error("slow overflow needs at least 4 keys")
if args.history:
    replay()
raw, summary = [], []
for index, case in enumerate(cases, 1):
    start = time.monotonic()
    groups = {}
    for trial in range(trials + 1):
        for row in run(case, trial):
            raw.append(row)
            if trial:
                groups.setdefault(row["op"], []).append(row)
    save("raw.csv", raw)
    for op, rows in groups.items():
        if len(rows) != trials:
            raise ValueError((case, op))
        # A slow subscriber can recover exclusively by resync. Never impute
        # latency or summarize a percentile absent from any measured trial.
        complete = [k for k in rows[0] if k != "trial" and all(k in r for r in rows)]
        med = {k: (op if k == "op" else case[0] if k == "case" else
                   statistics.median(r[k] for r in rows)) for k in complete}
        summary.append(med)
    save("median.csv", summary)
    print(index, "/", len(cases), *case, "ok", round(time.monotonic() - start, 3), flush=True)
print("Complete", len(cases), "cases", trials, "measured rounds", len(raw), "rows")
