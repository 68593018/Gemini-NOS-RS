"""Verify production scope and compare all original test names, including doctests."""
from collections import Counter
from pathlib import Path
import json
import re
import subprocess as sp
import sys
import tomllib

out = Path(sys.argv[1])
base = "f49286d752faff85ad061a7ecd43b63389b1b2ec"


def git(*args):
    return sp.check_output(["git", *args], text=True)


def check_jobs(file, branch, sha):
    jobs = json.loads((out/file).read_text())["jobs"]
    assert len(jobs) == 2
    assert {j["name"] for j in jobs} == {"verify (ubuntu-24.04-arm)", "verify (ubuntu-24.04)"}
    assert all(j["head_branch"] == branch and j["head_sha"] == sha and
               j["conclusion"] == "success" for j in jobs)
    print("PASS", branch, sha, "run", jobs[0]["run_id"])
    return jobs[0]["run_id"]


assert check_jobs("t19.json", "rs-t19", base) == 52629920602
assert check_jobs("main.json", "main", base) == 52634362784
assert "5b8bb7f..f49286d" in (out/"baseline.log").read_text()
check_jobs("code-ci.json", "rs-t20", "870b66a784082e07386eea6a7dbeb733de241900")
assert not git("diff", base, "--", "Cargo.lock", "Cargo.toml", "**/Cargo.toml")
changes = git("diff", base, "--name-only", "--", "crates", "products").splitlines()
storage = "crates/platform/src/data/storage.rs"
shared = "crates/platform/src/data/shared.rs"
assert set(changes) == {storage, shared, "crates/platform/tests/btree.rs",
                        "crates/platform/examples/t20-soak.rs"}
before = git("show", base+":"+storage).splitlines()
after = Path(storage).read_text().splitlines()
assert before[1:] == after[1:len(before)]
assert not any("PrefixStorage" in line for line in after[len(before):])
cut = "#[cfg(test)]\nmod public_wrap"
assert git("show", base+":"+shared).split(cut)[0] == Path(shared).read_text().split(cut)[0]
for path in changes + list(Path("tools/t20").glob("*.rs")):
    assert not re.search(r"\bunsafe\b", Path(path).read_text())
print(git("diff", base, "--numstat", "--", "crates", "products"))
print("PASS append", len(after)-len(before), "lines and change import, shared production code unchanged")
print("PASS no unsafe, no dependency changes, locked external packages",
      sum("source" in p for p in tomllib.loads(Path("Cargo.lock").read_text())["package"]))

def tests(log):
    return Counter(re.findall(r"^test (.*) \.\.\. ok$", log, re.M))


original = tests((out/"before.log").read_text())
assert original.total() == 114
verify = (out/"verify.log").read_text()
assert "Verification complete" in verify
for flags in ("", "--all-features ", "--release ", "--all-features --release "):
    suffix = "cargo test --workspace "+flags+"--locked"
    section, = [block for block in verify.split("\n$ ") if block.splitlines()[0].endswith(suffix)]
    actual = tests(section)
    assert actual.total() == 123 and not original-actual, original-actual
    print("PASS", suffix, "all 114 preserved, added", sorted((actual-original).elements()))
assert len(list((out/"trees").glob("*.tree"))) == 16
assert (out/"selections.log").read_text().count("PASS ") == 16
print("PASS 16 build selections")
