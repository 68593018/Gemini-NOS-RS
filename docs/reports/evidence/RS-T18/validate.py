"""Recheck release evidence from repo root, including data from both native jobs."""
from collections import Counter
import csv
from pathlib import Path
import hashlib
import json
import subprocess as sp

e = Path(__file__).parent


def read(name):
    return (e/name).read_text()


def rows(name):
    side = None  # Runtime configuration precedes the first release marker.
    for line in read(name).splitlines():
        if line.startswith("release "):
            side = line.split()[1]
        if line.startswith("DATA "):
            yield side, json.loads(line[5:])


def jobs(path, sha, run):
    data = json.loads(read(path))["jobs"]
    assert len(data) == 2
    label = "prototype" if run == 52543138296 else "verify"
    assert {job["name"] for job in data} == {label+" (ubuntu-24.04-arm)", label+" (ubuntu-24.04)"}
    for job in data:
        assert job["run_id"] == run and job["head_sha"] == sha and job["conclusion"] == "success"
        if run != 52543138296:
            assert all(step["conclusion"] == "success" for step in job["steps"])
        print("PASS", job["name"], job["html_url"], sha)


jobs("t17.json", "e653d896997b6a36e86ce02c6fb2d4f67d3c6877", 52543138296)
revision = "2fc5fc81aa2b6d1eefceec0128c4df118a9eb3e6"
jobs("ci-52548759894.json", revision, 52548759894)
sp.check_call(["git", "diff", "--exit-code", revision, "--", ".github", "crates", "products",
               "Cargo.toml", "Cargo.lock", "scripts", "tools", "rust-toolchain.toml"])
assert "Verification complete" in read("verify.log")
assert read("test-map.log").count("PASS cargo test") == 4
assert read("runtime-data.log").count("test result: ok. 1 passed") == 5
assert read("selections.log").count("PASS [") == 16
assert "Finished" in read("route-wasi.log")
assert "PASS external lock entries identical" in read("inventory.log")
assert read("algorithm.log").count("PASS ") == 27
assert "PASS identical" in read("startup.log")
assert hashlib.sha256((e/"startup.bin").read_bytes()).hexdigest() in read("startup.log")
checks = ["selections", "linux", "interface", "route", "forwarding", "management",
          "check-forwarding", "check-management", "router", "topology"]
checks.extend("runtime-"+mode for mode in ("current", "1", "2", "4", "auto"))
assert read("results").splitlines() == [name+" 0" for name in checks]
for name in checks:
    assert read(name+".log").strip()
for mode in ("current", "2"):
    assert "PASS M2 "+mode in read("topology.log")
print("PASS regression and startup")
sides = {"/tmp/t16/target/release", "/tmp/full/release"}
cycles = Counter()
for side, row in rows("cycles-idle.log"):
    if row.get("case") == "cycle":
        assert "remaining_tasks=0" in row["log"] and "runtime_shutdown=complete" in row["log"]
        cycles[side, row["mode"], row["trial"]] += 1
assert cycles == Counter((side, mode, i) for side in sides for mode in ("current", "2") for i in range(50))
for name, case, trials, sizes in [
        ("product", "startup", 5, (1000, 10000)), ("product", "addr", 5, (100,)),
        ("memory", "route", 7, (1000, 10000)), ("memory-repeat", "route", 21, (1000, 10000)),
        ("interface-repeat", "up", 20, (100,))]:
    counts = Counter((side, r["n"]) for side, r in rows(name+".log") if r.get("case") == case)
    assert counts == Counter({(side, n): trials for side in sides for n in sizes})
print("PASS perf samples and 200 clean shutdowns")

for side in ("before", "after"):
    assert read(side+"/controlled.log").count("real\t") == 3
assert json.loads(read("artifacts.json"))["total_count"] == 2
reports = ("summary", "crate-structure", "dependency-report", "model-migration", "regression",
           "performance-report", "verification")
for report in reports:
    assert Path("docs/reports/RS-T18-"+report+".md").stat().st_size > 100
matrix = list(csv.DictReader(read("matrix.csv").splitlines()))
assert [r["id"] for r in matrix] == ["V"+str(n) for n in range(1, 41)]
for row in matrix:
    assert row["result"] == "PASS"
    for name in row["evidence"].split(","):
        if name not in ("validation.log", "SHA256SUMS"):
            assert (e/name).stat().st_size > 0
print("PASS report and evidence coverage V1..V40")
