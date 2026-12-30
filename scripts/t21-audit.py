"""Check evidence against the approved baseline and current source tree."""
from collections import Counter
from pathlib import Path
import csv
import json
import re
import subprocess
import sys

out = Path(sys.argv[1])
base = "9d1ad08f0d5cda10511a7b97a774a2003a70fc22"


def git(*args):
    return subprocess.check_output(["git", *args], text=True)


for branch, sha, run in [("rs-t20", base, 52637960674), ("main", base, 52642223840),
                         ("rs-t21", "030e6b13bd9b457b8a6e5650314c5b751a251b8c", 52644492712)]:
    jobs = json.loads((out/f"{run}.json").read_text())["jobs"]
    assert {j["name"] for j in jobs} == {"verify (ubuntu-24.04-arm)", "verify (ubuntu-24.04)"}
    assert len(jobs) == 2 and all(j["head_branch"] == branch and j["head_sha"] == sha and
                                  j["run_id"] == run and j["conclusion"] == "success" for j in jobs)
    print("PASS", branch, sha, run)
assert not git("diff", base, "--", "Cargo.lock", "Cargo.toml", "**/Cargo.toml", "products")
paths = git("diff", base, "--name-only", "--", "crates", "tools").splitlines()
for path in paths:
    assert path.startswith(("tools/t21/", "crates/platform/src/data/", "crates/platform/examples/"))
    assert not re.search(r"\bunsafe\b", Path(path).read_text())
print("PASS dependencies unchanged, no new unsafe")
print(git("diff", base, "--numstat", "--", "crates"))


def tests(log):
    return Counter(re.findall(r"^test (.*) \.\.\. ok$", log, re.M))


before = tests((out/"before.log").read_text())
assert before.total() == 123
verify = (out/"verify.log").read_text()
assert "Verification complete" in verify
for flags in ("", "--all-features ", "--release ", "--all-features --release "):
    suffix = "cargo test --workspace "+flags+"--locked"
    section, = [x for x in verify.split("\n$ ") if x.splitlines()[0].endswith(suffix)]
    actual = tests(section)
    assert not before-actual, before-actual
    print("PASS", suffix, actual.total(), "including all 123 historical tests")
assert (out/"selections.log").read_text().count("PASS ") == 16
assert len(list((out/"trees").glob("*.tree"))) == 16
assert (out/"results").read_text().count("PASS ") == 21
print("PASS 16 selections, 21 regression stages")
nodes = (out/"nodes-new.log").read_text()
assert "8 passed; 0 failed" in nodes
for w in (32,128):
    assert (out/f"width{w}.ops").stat().st_size == 100000
    assert f"W={w} steps=100000" in nodes
    assert f"W={w} tail visits=" in nodes
    print("PASS", w, "trace, structural checks, visit counters")
for mode in ("current","multi"):
    log = (out/f"soak-{mode}.log").read_text()
    assert len(re.findall(r"^PASS .* ms=6\d{5} ", log, re.M)) == 4
    assert "tasks=0" in [line for line in log.splitlines() if line.startswith("ms=")][-1]
    assert "runtime dropped" in log
    print("PASS", mode, "four tables and task drain")
counts = Counter(tuple(row[1:5]) for row in csv.reader((out/"raw.csv").open()) if row[7]=="build")
for width in ("32","128"):
    for mode in ("hash","tree","trie"):
        for n in ("1000","10000","100000","1000000"):
            assert counts[width,n,mode,"random"] == 4
print("PASS release scales and rounds")

# Soak started before the test module and test-only wrap setter were appended.
from hashlib import sha256
for line in (out/"soak.sha256").read_text().splitlines():
    digest, path = line.split()
    if path.startswith("target/"):
        continue
    source = Path(path).read_text()
    if path.endswith("patricia.rs"):
        source = source.split('\n#[cfg(test)]\n#[path = ')[0]
    elif path.endswith("shared.rs"):
        source = source.split('\n#[cfg(test)]\npub(super) fn near_wrap')[0]
    elif path.endswith("key.rs"):
        source = source.replace('nos_contract::TableSpec','nos_platform::data::TableSpec')
    assert sha256(source.encode()).hexdigest() == digest, path
print("PASS soak source hashes after accounting for test additions and TableSpec re-export")
final_debug = tests((out/"final-debug.log").read_text())
assert not before+before-final_debug and final_debug.total() == 260
print("PASS both final Debug reruns including 7 new cases each")
