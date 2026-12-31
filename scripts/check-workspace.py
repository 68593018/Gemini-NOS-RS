#!/usr/bin/env python3
"""Verify M3 dependency directions, including optional, build and test edges."""
import json
from pathlib import Path
import subprocess

allowed = {
    "nos-contract": set(),
    "nos-platform": {"nos-contract"},
    "nos-model-interface": {"nos-contract"},
    "nos-model-route": {"nos-contract"},
    "nos-model-forwarding": {"nos-contract", "nos-model-route"},
    "nos-interface": {"nos-platform", "nos-model-interface"},
    "nos-route": {"nos-platform", "nos-model-interface", "nos-model-route"},
    "nos-forwarding": {"nos-platform", "nos-route", "nos-model-route", "nos-model-forwarding"},
}
allowed["nos-cli-spec"] = set()
for business in ("nos-interface", "nos-route", "nos-forwarding"):
    allowed[business].add("nos-cli-spec")
allowed["nos-management"] = set(allowed)
allowed["nos-router"] = set(allowed)
test_edges = {"nos-forwarding": {"nos-interface", "nos-model-interface"}}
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
            valid = allowed[name] | (test_edges.get(name, set()) if dep["kind"] == "dev" else set())
            if paths.get(Path(dep["path"])) != target or target not in valid:
                raise SystemExit(f"forbidden local edge: {name} -> {target}")
        elif target in allowed or name == "nos-contract":
            raise SystemExit(f"unexpected external edge: {name} -> {target}")
        print("  ", dep["kind"] or "normal", target, "optional" if dep["optional"] else "required")
