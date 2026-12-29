"""Verify RS-T10 evidence and, with a run ID, the final remote revision."""
import json
from pathlib import Path
import re
import subprocess
import sys
import urllib.request

base = "50674bc38f00344151922430418d6f5df549e2b3"
implementation = "19fa72237ed16380afec4ae91ebe33009bc63cf0"
docs = Path("docs/reports")
logs = docs / "evidence/RS-T10"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def check_jobs(payload, commit):
    jobs = payload["jobs"]
    assert {job["name"] for job in jobs} == {
        "verify (ubuntu-24.04-arm)", "verify (ubuntu-24.04)"}
    for job in jobs:
        assert job["head_sha"] == commit and job["conclusion"] == "success"
        for step in ("Run ./scripts/verify.sh", "Linux namespace integration",
                     "Interface namespace integration"):
            assert any(s["name"] == step and s["conclusion"] == "success"
                       for s in job["steps"]), job["html_url"]
        print("PASS", job["html_url"], commit)


regression = (logs / "regression.log").read_text()
assert "Verification complete" in regression and regression.count("84 preserved") == 2
assert "PASS python3 scripts/check-workspace.py" in regression
for test in ("unicast_unique_per_link", "names_and_mtu", "admin_is_independent_of_oper",
             "duplicate_events_do_not_republish_or_transfer_ownership"):
    assert regression.count(test + " ... ok") >= 2
print("PASS V1 V2 V4 V37")
functional = (logs / "functional.log").read_text()
cases = set(re.findall(r"\bV\d+\b", functional))
assert {"V3"} | {f"V{i}" for i in range(5, 34)} <= cases
assert "ENOBUFS" in functional and "PASS V32" in functional and "removed t10a-" in functional
for filename in ("stress.log", "stress-repeat.log"):
    stress = (logs / filename).read_text()
    assert "PASS V32" in stress and "removed t10a-" in stress and "2 received" in stress
    assert "PASS V33 50 start/stop" in stress and "PASS V34" in stress
    seconds, rounds, commits, applied = re.search(
        r"elapsed=([\d.]+)s rounds=(\d+) commits=(\d+) applied=(\d+) failed=0", stress).groups()
    assert float(seconds) >= 300 and int(rounds) >= 100
    assert int(commits) == int(applied) == 2 * int(rounds)
    assert "subscriber_resync=1" in stress and "confirmation_us P50=" in stress
    samples = re.findall(r"fd=(\d+) tasks=(\d+).*Threads:\s+(\d+)", stress)
    assert samples[0] == samples[1] == samples[-1] and samples[0][1] == "0"
    assert all(int(fd) == int(samples[0][0]) + 2 and tasks == "1"
               for fd, tasks, threads in samples[2:-1])
    print(filename, seconds, "s", commits, "applied")
print("PASS V3 V5-V34")
for file in ("summary", "design", "verification", "stability-report"):
    assert (docs / f"RS-T10-{file}.md").stat().st_size > 0
for file in ("README.md", "docs/architecture/software-architecture.md", "docs/development/roadmap.md"):
    assert "RS-T10" in Path(file).read_text()
roadmap = Path("docs/development/roadmap.md").read_text()
for key in ("M5", "13.6%", "1.9%", "38.98", "72.40", "|RS-T11|Route 业务|未启动|"):
    assert key in roadmap
for file in git("diff", "--name-only", base, "--", "crates", "products", "Cargo.toml").splitlines():
    assert file.startswith(("crates/network/", "crates/model/")), file
for file in Path("crates/network/src").rglob("*.rs"):
    code = file.read_text().split("#[cfg(test)]")[0]
    assert not re.search(r"\b(unsafe|Command|Runtime|spawn|rtnetlink|RouteManager|ForwardingManager)\b", code)
print("PASS V38")
check_jobs(json.loads((logs / "ci.json").read_text()), implementation)
print("PASS V35 V36")
if len(sys.argv) == 2:
    run = int(sys.argv[1])
    sha = git("rev-parse", "HEAD")
    assert git("branch", "--show-current") == "main"
    assert sha == git("rev-parse", "origin/main") == git("ls-remote", "origin", "refs/heads/main").split()[0]
    assert not git("status", "--porcelain")
    url = f"https://api.github.com/repos/68593018/Gemini-NOS-RS/actions/runs/{run}/jobs"
    with urllib.request.urlopen(url, timeout=30) as response:
        check_jobs(json.load(response), sha)
    print("PASS V39", sha, run, "main clean")
