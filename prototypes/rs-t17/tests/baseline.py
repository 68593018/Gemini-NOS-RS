"""Recheck the pinned T16 delivery and distinguish remote CI from local edits."""
import json
from pathlib import Path
import subprocess as sp
import re

root = Path(__file__).resolve().parents[3]
repo = "68593018/Gemini-NOS-RS"
base = "b1b9607533990d139d96be11f864a15f2836ad94"
prior = "483bc3d79d453bf8747ea25f5cb4f1b48f6e7dd7"


def git(*args):
    return sp.check_output(["git", *args], cwd=root, text=True).strip()


def jobs(run, sha):
    url = f"https://api.github.com/repos/{repo}/actions/runs/{run}/jobs"
    data = json.loads(sp.check_output(["curl", "--max-time", "30", "--retry", "2", "-fsSL", url]))
    assert len(data["jobs"]) == 2
    for job in data["jobs"]:
        print(run, job["head_sha"], job["name"], job["conclusion"], job["html_url"])
        assert job["head_sha"] == sha and job["conclusion"] == "success"
    assert {j["name"].split("(")[1] for j in data["jobs"]} == {"ubuntu-24.04)", "ubuntu-24.04-arm)"}


assert repo in git("remote", "get-url", "origin")
branches = git("ls-remote", "origin", "refs/heads/main", "refs/heads/rs-t17")
print(branches)
assert base + "\trefs/heads/main" in branches
assert git("merge-base", prior, base) == base
git("merge-base", "--is-ancestor", prior, "HEAD")
print(git("log", "-6", "--oneline", prior))
print("Working HEAD", git("rev-parse", "HEAD"))
paths = ["crates", "products", "Cargo.toml", "Cargo.lock", "scripts", "tools", "rust-toolchain.toml"]
git("diff", "--exit-code", base, "--", *paths)
assert not git("ls-files", "--others", "--exclude-standard", "--", *paths)
report = git("show", base + ":docs/reports/RS-T16-verification.md")
summary = git("show", base + ":docs/reports/RS-T16-summary.md")
print(summary.splitlines()[2])
assert "CONDITIONAL READY" in summary
assert len(re.findall(r"^\|V\d+\|PASS\|", report, re.M)) == 25
print("T16 report 25 PASS, evidence hashes")
folder = root/"docs/reports/evidence/RS-T16"
git("diff", "--exit-code", base, "--", "docs/reports/evidence/RS-T16")
sp.run(["sha256sum", "-c", "SHA256SUMS"], cwd=folder, check=True)
for run, sha in [(52480049168, json.loads((folder/"ci-52480049168.json").read_text())["head_sha"]),
                 (52481144771, base), (52492731222, prior)]:
    git("merge-base", "--is-ancestor", sha, prior)
    jobs(run, sha)
print("PASS baseline")
