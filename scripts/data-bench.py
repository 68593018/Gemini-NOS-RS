"""Run the release matrix and preserve warmups, samples and column medians."""
import csv
from pathlib import Path
import resource
import statistics
import subprocess
import sys

out = Path(sys.argv[1])
columns = "mode n size subscribers capacity concurrent_readers".split()
metrics = ("write_ns read_ns p50_ns p95_ns p99_ns peak_kib modified write_locks "
           "snapshots records notify resumes consumed cpu_us writes_s reads_s mean_batch_ns").split()


def matrix():
    for n in (10_000, 100_000, 1_000_000):
        for mode in ("hash", "typed", "single"):
            yield mode, n, 1, 0, 0
        yield "batch", n, 64, 0, 0
    for subscribers in (0, 1, 4, 8):
        if subscribers:
            yield "single", 100_000, 1, subscribers, 0
        for size in (1, 16, 64, 256, 1024):
            if subscribers or size != 64:
                yield "batch", 100_000, size, subscribers, 0
    for readers in (1, 4):
        for size in (1, 64, 1024):
            yield "batch", 100_000, size, 0, readers


def cpu():
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return usage.ru_utime + usage.ru_stime


with (out / "raw.csv").open("w") as raw, (out / "median.csv").open("w") as summary:
    log, median = csv.writer(raw), csv.writer(summary)
    log.writerow(columns + ["trial"] + metrics)
    median.writerow(columns + metrics)
    for case in matrix():
        mode, n, size, subs, readers = case
        key = [mode, n, size, subs, n if subs else 0, readers]
        rows = []
        for trial in range(4):
            before = cpu()
            output = subprocess.check_output(
                ["target/release/examples/data-bench", *map(str, case)], text=True, timeout=60)
            elapsed = round((cpu() - before) * 1e6)
            row = list(map(int, output.strip().split(",")))
            batches = (n + size - 1) // size
            if mode in ("single", "batch"):
                assert row[7:] == [batches, batches, batches * subs, batches * subs, subs, subs]
            row += [elapsed, round(n * 1e9 / row[0]), round(n * max(1, readers) * 1e9 / row[1]),
                    round(row[0] / batches)]
            log.writerow(key + [trial] + row)
            print(*key, trial, *row, flush=True)
            if trial:
                rows.append(row)
        median.writerow(key + list(map(statistics.median, zip(*rows))))
