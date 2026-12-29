#!/usr/bin/env python3
"""Verify M2 dependency directions, including optional, build and test edges."""
import json
from pathlib import Path
import subprocess

allowed = {
    "nos-contract": set(),
    "nos-platform": {"nos-contract"},
    "nos-model": {"nos-contract"},
    "nos-network": {"nos-model", "nos-platform"},
    "nos-management": {"nos-network", "nos-model", "nos-platform"},
    "nos-router": {"nos-management", "nos-network", "nos-model", "nos-platform"},
}
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--format-version", "1", "--no-deps", "--locked",
]))
packages = metadata["packages"]
if len(packages) != len(allowed) or {p["name"] for p in packages} != set(allowed):
    raise SystemExit("unexpected workspace membership")
paths = {Path(p["manifest_path"]).parent: p["name"] for p in packages}
for package in sorted(packages, key=lambda p: p["name"]):
    name = package["name"]
    kind = "bin" if name == "nos-router" else "lib"
    if not any(kind in target["kind"] for target in package["targets"]):
        raise SystemExit(f"{name} lacks {kind} target")
    print(name, kind)
    for dep in package["dependencies"]:
        target = dep["name"]
        if name != "nos-platform" and "netlink" in target:
            raise SystemExit(f"Netlink access outside Platform: {name} -> {target}")
        if "path" in dep:
            if paths.get(Path(dep["path"])) != target or target not in allowed[name]:
                raise SystemExit(f"forbidden local edge: {name} -> {target}")
        elif target in allowed or name == "nos-contract":
            raise SystemExit(f"unexpected external edge: {name} -> {target}")
        print("  ", dep["kind"] or "normal", target, "optional" if dep["optional"] else "required")
