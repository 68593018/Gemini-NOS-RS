"""Build standalone measurement binaries with the existing locked dependencies."""
import json
from pathlib import Path
import subprocess as sp

for profile in (False, True):
    flags = ["--features", "bench-profile"] if profile else []
    build = sp.check_output(["cargo", "build", "--locked", "--release", "-p", "nos-platform",
                             "--example", "t19-public", "--message-format=json", *flags], text=True)
    files = [f for event in map(json.loads, build.splitlines()) for f in event.get("filenames", [])
             if f.endswith((".rlib", ".so"))]
    args = ["--cfg", "profile"] if profile else []
    for name in ("nos_platform", "tokio", "serde_json"):
        lib, = [f for f in files if Path(f).name == f"lib{name}.rlib" or
                Path(f).name.startswith(f"lib{name}-")]
        args.extend(["--extern", name+"="+lib])
    binary = "target/t20-profile" if profile else "target/t20-measure"
    sp.run(["rustc", "--edition=2024", "-O", "-Dwarnings", "tools/t20/measure.rs", *args, "-o", binary,
            *sorted({"-Ldependency="+str(Path(f).parent) for f in files})], check=True)
