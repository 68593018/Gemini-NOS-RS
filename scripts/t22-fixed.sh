#!/usr/bin/env bash
# Fresh process per sample so a released empty-table allocation cannot mask the Reader vector.
set -euo pipefail
python3 - <<'PY'
import json
from pathlib import Path
import subprocess as sp
build=sp.check_output(["cargo","build","--locked","--release","-p","nos-platform","--message-format=json"],text=True)
files=[f for event in map(json.loads,build.splitlines()) for f in event.get("filenames",[]) if f.endswith((".rlib",".so"))]
lib,=[f for f in files if Path(f).name.startswith("libnos_platform")]
sp.run(["rustc","--edition=2024","-O","-Dwarnings","tools/t22/fixed.rs","--extern","nos_platform="+lib,
        "-o","target/t22-fixed",*sorted({"-Ldependency="+str(Path(f).parent) for f in files})],check=True)
PY
for i in 0 1 2 3; do target/t22-fixed; done
