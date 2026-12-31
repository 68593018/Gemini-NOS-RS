"""Compile the two standalone command examples against the production Cargo graph."""
from pathlib import Path
import subprocess as sp
import json
import re

artifact=sp.check_output(["cargo","build","--locked","--release","-p","nos-router",
                          "--message-format=json"],text=True)
libs={}
search=set()
for record in map(json.loads,artifact.splitlines()):
    for file in record.get("filenames",[]):
        if file.endswith((".rlib",".so")):
            search.add("-Ldependency="+str(Path(file).parent))
        if file.endswith(".rlib"):
            libs[record["target"]["name"]]=file
out=Path("target/t32")
examples=re.findall(r"```rust\n(.*?)```",Path("docs/reports/RS-T32-cli-design.md").read_text(),re.S)
assert len(examples)==2
for i,example in enumerate(examples):
    source=out/f"example{i}.rs"
    source.write_text(example)
    args=["rustc","--crate-type=lib","--edition=2024","-Adead_code","--emit=metadata",
          "--out-dir",str(out),*sorted(search)]
    for name in ("nos_platform","nos_cli_spec","nos_model_route","nos_model_interface","nos_route"):
        args.extend(["--extern",f"{name}={libs[name]}"])
    sp.run([*args,source],check=True)
    print("PASS",source)
