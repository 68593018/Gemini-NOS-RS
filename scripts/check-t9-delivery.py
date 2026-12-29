"""Check RS-T9 evidence, architecture limits and optional final GitHub run."""
import json
from pathlib import Path
import re
import subprocess
import sys
import urllib.request

base = "ce2ebc59a1689eb03c10b7a661586f28e22d9c77"
reports = Path("docs/reports")
evidence = reports / "evidence/RS-T9"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def verify_jobs(data, sha):
    jobs = data["jobs"]
    assert {job["name"] for job in jobs} == {
        "verify (ubuntu-24.04-arm)", "verify (ubuntu-24.04)"}
    for job in jobs:
        assert job["head_sha"] == sha and job["conclusion"] == "success"
        for step in ("Run ./scripts/verify.sh", "Linux namespace integration"):
            assert any(s["name"] == step and s["conclusion"] == "success"
                       for s in job["steps"]), job["html_url"]
        print(job["html_url"], sha, "PASS")


for name in ("summary", "design", "verification", "dependency-report", "stability-report"):
    assert (reports / f"RS-T9-{name}.md").stat().st_size > 0
roadmap = Path("docs/development/roadmap.md").read_text()
for item in ("nos-network", "M5", "Query API", "13.6%", "1.9%", "38.98", "72.40",
             "RS-T15", "|RS-T10|Interface 业务|未启动|"):
    assert item in roadmap
print("PASS V33")
for path in git("diff", "--name-only", base, "--", "Cargo.toml", "crates", "products").splitlines():
    assert path in ("crates/platform/src/lib.rs", "crates/platform/Cargo.toml") or (
        path.startswith("crates/platform/src/linux/"))
linux = Path("crates/platform/src/linux")
production = [p for p in linux.glob("*.rs") if p.name != "tests.rs"]
for path in production:
    assert not re.search(r"\b(unsafe|Command|Runtime|Manager|spawn|onlink|unwrap|expect|panic)\b",
                         path.read_text()), path
assert 'unsafe_code = "forbid"' in Path("Cargo.toml").read_text()
print("PASS V34, production module lines", sum(len(p.read_text().splitlines()) for p in production))
kernel = (evidence / "kernel.log").read_text()
stress = (evidence / "stress.log").read_text()
assert "100 request + subscription cycles passed" in stress
elapsed, rounds = re.search(r"PASS V28 elapsed=([\d.]+)s rounds=(\d+)", stress).groups()
assert float(elapsed) >= 300 and int(rounds) >= 100 and "anomalies=0" in stress
for log in (kernel, stress):
    assert "removed t9a-" in log
observed = set(re.findall(r"\bV\d+\b", kernel + stress))
assert {f"V{i}" for i in range(4, 29)} <= observed
verify_jobs(json.loads((evidence / "ci.json").read_text()),
            "fc406d0d3bb16643c8f7e23643ef03d5af776360")
print("PASS V4-V28 V30 V31")
if len(sys.argv) == 2:
    head = git("rev-parse", "HEAD")
    assert git("branch", "--show-current") == "main"
    assert git("ls-remote", "origin", "refs/heads/main").split()[0] == head
    assert not git("status", "--porcelain")
    run_id = int(sys.argv[1])
    api = f"https://api.github.com/repos/68593018/Gemini-NOS-RS/actions/runs/{run_id}"
    with urllib.request.urlopen(api + "/jobs", timeout=30) as response:
        verify_jobs(json.load(response), head)
    print("PASS V35 main clean", head, run_id)
else:
    print("V35 requires the final GitHub Actions run ID as argument")
