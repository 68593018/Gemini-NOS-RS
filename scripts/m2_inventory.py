"""Rebuild the M2 source and dependency inventory from the reviewed base."""
from collections import Counter
import csv
import json
from pathlib import Path
import re
import subprocess as sp
import sys
import tomllib

BASE = "03260dbc42f26794683c5327119b06af28661414"
out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)


def run(*args):
    return sp.check_output(args, text=True)


def write(name, fields, rows):
    with (out/name).open("w") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(fields.split())
        writer.writerows(rows)


sp.check_call(["git", "diff", "--exit-code", BASE, "--", "Cargo.toml", "Cargo.lock",
               "rust-toolchain.toml", "crates", "products", "tools"])
files = run("git", "ls-tree", "-r", "--name-only", BASE, "crates", "products", "tools",
            "scripts", ".github/workflows").splitlines()
rows = []
groups = {}
for path in files:
    if not path.endswith((".rs", ".py", ".sh", ".yml")):
        continue
    group = "/".join(path.split("/")[:3]) if path.endswith(".rs") and not path.startswith(
        "tools/") else path.split("/")[0]
    lines = run("git", "show", BASE+":"+path).splitlines()
    nonempty = sum(bool(line.strip()) for line in lines)
    comments = sum(line.lstrip().startswith("//" if path.endswith(".rs") else "#") for line in lines)
    tokens = sum(len(re.findall(r"\bunsafe\b", line)) for line in lines) if path.endswith(".rs") else 0
    values = [len(lines), nonempty, nonempty-comments, tokens]
    rows.append([group, path, *values])
    groups[group] = [x+y for x, y in zip(groups.get(group, [0]*4), values)]
write("files.csv", "group path physical nonblank nonblank_noncomment unsafe_tokens", rows)
for key, counts in groups.items():
    print(key, *counts)
assert all(not v[-1] for v in groups.values())
manifest = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]
assert manifest["lints"]["rust"]["unsafe_code"] == "forbid"
for member in manifest["members"]:
    assert tomllib.loads(Path(member, "Cargo.toml").read_text())["lints"]["workspace"]

meta = json.loads(run("cargo", "metadata", "--locked", "--all-features", "--format-version", "1"))
lock = {(x["name"], x["version"]): x for x in tomllib.loads(Path("Cargo.lock").read_text())["package"]
        if "source" in x}
trees = []
for arch in ("aarch64", "x86_64"):
    tree = run("cargo", "tree", "--locked", "-p", "nos-router", "--edges", "normal,build",
               "--target", arch+"-unknown-linux-gnu", "--prefix", "none")
    trees.append(set(re.findall(r"^(\S+) v(\S+)", tree, re.M)))
    print(arch, "router normal+build external", len(trees[-1] & lock.keys()))
    (out/(arch+".tree")).write_text(tree)
packages = []
for p in meta["packages"]:
    if not p["source"]:
        print(p["name"], "normal edges", sorted(d["name"] for d in p["dependencies"] if not d["kind"]))
        continue
    key = p["name"], p["version"]
    assert p["license"] and lock[key]["source"] == p["source"]
    packages.append([*key, p["license"], p["rust_version"], *(int(key in t) for t in trees),
                     p["source"], lock[key]["checksum"]])
assert len(packages) == len(lock)
print("external", len(lock), Counter(x[2] for x in packages))
write("dependencies.csv", "name version license rust_version arm64 x86_64 source checksum", packages)
