"""Reproduce RS-T8 lock, source, line-count and test checks at the two commits."""
from pathlib import Path
from collections import Counter
import re
import subprocess
import tomllib

base, tip = "b9be2b0", "0bd9856"
out = Path(__file__).parent


def git(*args):
    return subprocess.check_output(["git", *args], text=True)


def source(ref, path):
    return git("show", f"{ref}:{path}")


def external(ref):
    return [p for p in tomllib.loads(source(ref, "Cargo.lock"))["package"] if "source" in p]


assert external(base) == external(tip)
print("Unchanged registry entries incl. checksums and dependency lists:", len(external(tip)))
for pkg in external(tip):
    print(pkg["name"], pkg["version"])

for ref in [base, tip]:
    print(ref, git("rev-parse", ref).strip())
    for folder in ["crates/contract", "crates/platform", "crates/model", "crates/network",
                   "crates/management", "products/router", "scripts", "tools"]:
        loc = dict(code=0, tests=0, docs=0, comments=0)
        for path in git("ls-tree", "-r", "--name-only", ref, "--", folder).splitlines():
            if not path.endswith((".rs", ".sh", ".py")):
                continue
            test = "/tests/" in path
            doc = False
            for line in source(ref, path).splitlines():
                s = line.strip()
                if not s:
                    continue
                if s.startswith(("///", "//!")):
                    body = s[3:].strip()
                    if body.startswith("```"):
                        doc = not doc
                    elif doc and body and not body.startswith("//"):
                        loc["docs"] += 1
                        continue
                if s.startswith("//" if path.endswith(".rs") else "#") or s.startswith('"""'):
                    loc["comments"] += 1
                    continue
                if s == "#[cfg(test)]" or s == '#[cfg(feature = "test-model")]':
                    test = True
                loc["tests" if test else "code"] += 1
        print(folder, loc)

paths = {"data":"TableSpec", "config":"Validate"}
contract = source(tip, "crates/contract/src/lib.rs")
for module, name in paths.items():
    path = f"crates/platform/src/{module}/mod.rs"
    old = source(base, path)
    start = old.rindex("\n\n", 0, old.index("pub trait " + name)) + 2
    end = old.index("\n}", start) + 2
    assert old[start:end] in contract
    assert old[:start]+f"pub use nos_contract::{name};"+old[end:] == source(tip, path)
    print(path, name, "exact definition + documentation moved; only re-export replaces it")
changes = git("diff", "--name-only", base, tip, "--", "crates/platform/src",
              "crates/platform/tests", "tools", "docs/reports/evidence").splitlines()
assert changes == ["crates/platform/src/config/mod.rs", "crates/platform/src/data/mod.rs",
                   "crates/platform/tests/contracts.rs"]
print("Tracked platform sources, tests, tools and history; exhaustive delta:", changes)


def tests(text):
    return Counter(re.sub(r'\(line \d+\)', '(line)', name)
            for name in re.findall(r"^test (.+?) \.\.\. ok$", text, re.M))


before = tests((out/"before.log").read_text().split("$ cargo test --workspace --doc")[0])
after = (out/"after.log").read_text()
assert before.total() == 76
for mode, part in [("debug", after.split("$ cargo test --workspace --doc")[0]),
                   ("release", after.split("$ timeout 180s cargo test --workspace --release")[1])]:
    actual = tests(part)
    print(mode, actual.total(), "missing", sorted(before-actual), "added", sorted(actual-before))
    assert actual >= before and actual.total() == 79
