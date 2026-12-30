"""Observe test threads through process exit. Only process/thread IDs are read."""
from pathlib import Path
import sys
import time

pids = [Path("/proc") / pid for pid in sys.argv[1:]]
last = {}
while pids:
    for proc in pids.copy():
        try:
            ids = sorted(x.name for x in (proc / "task").iterdir())
        except FileNotFoundError:
            ids = []
        if ids != last.get(proc):
            print(time.time(), proc.name, ids, flush=True)
            last[proc] = ids
        if not ids:
            pids.remove(proc)
    time.sleep(.005)
