"""Collect each isolated single-writer test in its own release process."""
from pathlib import Path
import json
import os
import subprocess as sp
import time
from perf_lab import emit, proc_stats

build = sp.check_output(["cargo", "test", "--locked", "--release", "-p", "nos-router",
                         "--test", "runtime_data", "--no-run", "--message-format=json"], text=True)
binary, = [r["executable"] for r in map(json.loads, build.splitlines())
           if r.get("target", {}).get("name") == "runtime_data" and r.get("executable")]
modes = ["current", "1", "2", "4", "auto"]
for trial in range(5):
    for mode in modes:
        with sp.Popen([binary, "--ignored", "--nocapture"], text=True, stdout=sp.PIPE,
                      env=os.environ | {"NOS_BENCH_MODE": mode}) as process:
            peak = {}
            while process.poll() is None:
                try:
                    usage = proc_stats(Path("/proc", str(process.pid)))
                except OSError:
                    break
                for key, value in usage.items():
                    peak[key] = max(peak.get(key, 0), value)
                time.sleep(.01)
            raw = process.communicate(timeout=30)[0]
            assert process.returncode == 0 and "1 passed" in raw
            emit(case="core", trial=trial, mode=mode, peak=peak, raw=raw)
    modes = modes[1:]+modes[:1]
