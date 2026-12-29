"""Compile the single-binary split timing probe using the workspace artifacts."""
import json
from pathlib import Path
import subprocess as sp

build = sp.check_output(["cargo", "build", "--locked", "--release", "-p", "nos-platform",
                         "--example", "t19-public", "--message-format=json"], text=True)
files = [f for event in map(json.loads, build.splitlines()) for f in event.get("filenames", [])
         if f.endswith((".rlib", ".so"))]
args = []
for name in ("nos_platform", "tokio"):
    lib, = [f for f in files if Path(f).name == f"lib{name}.rlib" or
            Path(f).name.startswith(f"lib{name}-")]
    args.extend(["--extern", name+"="+lib])
binary = "target/t19-phases"
sp.run(["rustc", "--edition=2024", "-O", "tools/t19/phases.rs", *args, "-o", binary,
        *sorted({"-Ldependency="+str(Path(f).parent) for f in files})], check=True)
sp.run([binary], check=True)
