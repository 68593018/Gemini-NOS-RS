"""Check RS-T11 evidence, architecture boundaries and optional final Actions run."""
import json
from pathlib import Path
import re
import subprocess
import sys
import urllib.request

base = "68eb14c16b7c8d703df5945c6614c36ba84d0bc9"
implementation = "5775adafb7f45f9e9c79c94366c2448815f93418"
reports = Path("docs/reports")
logs = reports / "evidence/RS-T11"


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def check_jobs(payload, commit):
    jobs = payload["jobs"]
    assert {job["name"] for job in jobs} == {
        "verify (ubuntu-24.04-arm)", "verify (ubuntu-24.04)"}
    for job in jobs:
        assert job["head_sha"] == commit and job["conclusion"] == "success"
        for step in ("Run ./scripts/verify.sh", "Linux namespace integration",
                     "Interface namespace integration", "Route namespace integration"):
            assert any(s["name"] == step and s["conclusion"] == "success"
                       for s in job["steps"]), job["html_url"]
        print("PASS", job["html_url"], commit)


regression = (logs / "regression.log").read_text()
assert regression.count("88 preserved, 93 passed") == 2
assert "Verification complete" in regression and "PASS V4" in regression
assert "PASS python3 scripts/check-workspace.py" in regression
for test in ("canonical_and_length", "gateway_validation_and_normalized_duplicates",
             "unusable_and_unknown_oper", "ambiguous_local_broadcast_and_network",
             "direct_longest_match_and_point_to_point"):
    assert regression.count(test + " ... ok") == 2
print("PASS V1-V4 V42")
functional = (logs / "functional.log").read_text()
cases = set(re.findall(r"\bV\d+\b", functional))
assert {f"V{i}" for i in range(5, 38)} <= cases
assert "ENOBUFS" in functional and "2 received" in functional and "removed t11a-" in functional
print("PASS V5-V37")
for name in ("stress.log", "stress-repeat.log"):
    stress = (logs / name).read_text()
    assert "50 interface + route restarts OK" in stress
    assert "PASS V38" in stress and "PASS V37" in stress and "removed t11a-" in stress
    seconds, rounds, commits, notices, recovered = re.search(
        r"elapsed=([\d.]+)s rounds=(\d+) commits=(\d+) notices=(\d+) slow_resync=(\d+) interface_losses=0",
        stress).groups()
    assert float(seconds) >= 300 and int(commits) == int(notices) == 3 * int(rounds)
    assert rounds == recovered
    samples = re.findall(r"fd=(\d+) tasks=(\d+).*Threads:\s+(\d+)", stress)
    assert samples[0] == samples[1] == samples[-1] and samples[0][1] == "0"
    assert len(samples) > 3 and all(int(fd) == int(samples[0][0]) + 2 and tasks == "2"
                                    for fd, tasks, _ in samples[2:-1])
    print("PASS V38", name, seconds, "s", commits, "commits")
scale = (logs / "scale.log").read_text()
for n in (100, 1000, 10000):
    part = scale.split(f"memory static_routes={n}\n")[1].split("memory static_routes")[0]
    for action in ("build", "commit", "withdraw", "restore"):
        expected = n + 1 if action != "commit" else 1
        assert re.search(fr"{action} us=\d+ changes={expected} ", part)
assert "PASS V39" in scale
print("PASS V39")
for file in ("summary", "design", "verification", "stability-report"):
    assert (reports / f"RS-T11-{file}.md").stat().st_size > 0
for file in ("README.md", "docs/architecture/software-architecture.md", "docs/development/roadmap.md"):
    assert "RS-T11" in Path(file).read_text()
roadmap = Path("docs/development/roadmap.md").read_text()
for key in ("M5", "13.6%", "1.9%", "38.98", "72.40", "RS-T10", "|RS-T12|Forwarding 业务|未启动|"):
    assert key in roadmap
for file in git("diff", "--name-only", base, "--", "crates", "products", "Cargo.toml").splitlines():
    if file == "crates/platform/src/config/persistence.rs":
        original = git("show", f"{base}:{file}")
        current = Path(file).read_text()
        assert original.split("#[cfg(test)]")[0] == current.split("#[cfg(test)]")[0]
        assert original.split("        fn path(&self)", 1)[1] == current.strip().split("        fn path(&self)", 1)[1]
    else:
        assert file.startswith(("crates/network/", "crates/model/")), file
for file in Path("crates/network/src/route").rglob("*.rs"):
    code = file.read_text().split("#[cfg(test)]")[0]
    assert not re.search(r"\b(unsafe|Command|Runtime|spawn|linux|rtnetlink|ForwardingManager|FibTable)\b", code)
print("PASS V43")
check_jobs(json.loads((logs / "ci.json").read_text()), implementation)
print("PASS V40 V41")
if len(sys.argv) == 2:
    run = int(sys.argv[1])
    sha = git("rev-parse", "HEAD")
    assert git("branch", "--show-current") == "main"
    assert sha == git("rev-parse", "origin/main") == git("ls-remote", "origin", "refs/heads/main").split()[0]
    assert not git("status", "--porcelain")
    url = f"https://api.github.com/repos/68593018/Gemini-NOS-RS/actions/runs/{run}/jobs"
    with urllib.request.urlopen(url, timeout=30) as response:
        check_jobs(json.load(response), sha)
    print("PASS V44", sha, run, "main clean")
