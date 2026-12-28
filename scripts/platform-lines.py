#!/usr/bin/env python3
"""Count tracked Platform Rust lines by role at two Git revisions (repo root)."""
import argparse
import subprocess
from collections import Counter


def git(*args):
    return subprocess.check_output(["git", *args], text=True)


def count(revision):
    totals = Counter()
    paths = git("ls-tree", "-r", "--name-only", revision, "--", "crates/platform")
    for path in paths.splitlines():
        if not path.endswith(".rs"):
            continue
        lines = git("show", f"{revision}:{path}").splitlines()
        if "/generated/" in path or path.endswith(".generated.rs"):
            totals["generated"] += sum(bool(line.strip()) for line in lines)
            continue
        role = "integration" if "/tests/" in path else "production"
        example = False
        for raw in lines:
            line = raw.strip()
            if not line:
                continue
            if line.startswith(("///", "//!")):
                body = line[3:].strip()
                if body.startswith("```"):
                    example = not example
                elif example and body and not body.startswith("//"):
                    totals["doctest"] += 1
                    continue
            if line.startswith("//"):
                totals["comments"] += 1
                continue
            # Platform keeps its cfg(test) modules at the end of src files.
            if line == "#[cfg(test)]" and role == "production":
                role = "unit"
            totals[role] += 1
        if example:
            raise ValueError(f"Unclosed documentation fence in {path}")
    return totals


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("base")
parser.add_argument("head", nargs="?", default="HEAD")
args = parser.parse_args()
base, head = count(args.base), count(args.head)
print("category       base    head   delta")
for name in ("production", "comments", "unit", "integration", "doctest", "generated"):
    print(f"{name:12} {base[name]:6} {head[name]:7} {head[name]-base[name]:+7}")
