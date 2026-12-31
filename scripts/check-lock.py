"""Keep the T27 lock invariant except for the explicit T32 CLI edges."""
import subprocess
import sys
import tomllib
from pathlib import Path

before = tomllib.loads(subprocess.check_output(["git", "show", sys.argv[1]+":Cargo.lock"], text=True))
after = tomllib.loads(Path("Cargo.lock").read_text())
after["package"].remove(dict(name="nos-cli-spec", version="0.1.0"))
for p in after["package"]:
    if p["name"] in ("nos-interface", "nos-route", "nos-forwarding", "nos-management"):
        p["dependencies"].remove("nos-cli-spec")
    if p["name"] == "nos-management":
        p["dependencies"].remove("nix")
assert before == after, "unexpected Cargo.lock change"
