"""RS-T9 lockfile and RustSec snapshot review. Python 3.11+, local advisory-db checkout."""
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

db = Path(sys.argv[1])
base = "ce2ebc59a1689eb03c10b7a661586f28e22d9c77"


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def versions(lock):
    return {(p["name"], p["version"]) for p in tomllib.loads(lock)["package"] if "source" in p}


def numeric(version):
    return tuple(map(int, version.split(".")))


print("RustSec", run("git", "-C", db, "rev-parse", "HEAD"))
assert (db / "crates/bytes/RUSTSEC-2026-0007.md").is_file()
old = versions(run("git", "show", base + ":Cargo.lock"))
new = versions(Path("Cargo.lock").read_text())
assert old <= new
print("external lock entries", len(old), "->", len(new), "added", len(new-old))
for name, version in sorted(new):
    print("+" if (name, version) not in old else "=", name, version)
    for path in sorted((db / "crates" / name).glob("RUSTSEC-*.md")):
        data = tomllib.loads(path.read_text().split("```toml")[1].split("```")[0])
        patched = data["versions"]["patched"]
        print(" ", path.stem, patched)
        # Conservative proof for this snapshot only. Fail closed on other ranges.
        bounds = [s[2:].strip() for s in patched if re.fullmatch(r">=\s*\d+\.\d+\.\d+", s)]
        assert any(numeric(version) >= numeric(s) for s in bounds), path
meta = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1",
                      "--all-features", "--filter-platform", "aarch64-unknown-linux-gnu"))
for package in meta["packages"]:
    if package["source"]:
        print(package["name"], package["version"], package["license"], package["rust_version"])
edges = {node["id"]: {dep["pkg"] for dep in node["deps"]
                     if any(k["kind"] != "dev" for k in dep["dep_kinds"])}
         for node in meta["resolve"]["nodes"]}
for name in ("rtnetlink", "netlink-packet-route", "netlink-proto"):
    root = next(p["id"] for p in meta["packages"] if p["name"] == name)
    direct = edges[root]
    closure = set(direct)
    while extra := set().union(*(edges[n] for n in closure)) - closure:
        closure.update(extra)
    print(name, "direct", len(direct), "indirect only", len(closure - direct))
print("PASS V2")
