"""Standalone test-only monomorphizations for 100 distinct TableSpec types."""
import json
from pathlib import Path
import resource
import subprocess as sp
import time

build = sp.check_output(["cargo", "build", "--locked", "--release", "-p", "nos-platform",
                         "--message-format=json"], text=True)
files = [f for event in map(json.loads, build.splitlines()) for f in event.get("filenames", [])
         if f.endswith((".rlib", ".so"))]
library, = [f for f in files if Path(f).name.startswith("libnos_platform")]
binary = "target/t19-directory"
sp.run(["rustc", "--edition=2024", "-O", "tools/t19/directory.rs", "--extern",
        "nos_platform="+library, "-o", binary,
        *sorted({"-Ldependency="+str(Path(f).parent) for f in files})], check=True)
for trial in range(4):
    for n in (10, 100):
        for count in (1, 4, 16):
            before = resource.getrusage(resource.RUSAGE_CHILDREN)
            start = time.monotonic()
            rows = sp.check_output([binary, str(n), str(count)], text=True)
            elapsed = time.monotonic() - start
            end = resource.getrusage(resource.RUSAGE_CHILDREN)
            cpu = end.ru_utime + end.ru_stime - before.ru_utime - before.ru_stime
            print(json.dumps(dict(trial=trial, tables=n, instances=count, cpu_s=cpu,
                                  process_s=elapsed, results=list(map(json.loads, rows.splitlines())))))
