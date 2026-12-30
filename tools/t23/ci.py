"""Validate both native Verify jobs and archive a compact API receipt."""
import json
import subprocess
import sys

run, branch, sha = sys.argv[1:]
url = f"https://api.github.com/repos/68593018/Gemini-NOS-RS/actions/runs/{run}"
def fetch(path):
    return json.loads(subprocess.check_output(["curl", "-fsS", "--retry", "3", url + path]))
data = fetch("")
assert (data["head_branch"], data["head_sha"], data["conclusion"]) == (branch, sha, "success")
jobs = fetch("/jobs?per_page=29")["jobs"]
assert sorted(j["name"] for j in jobs) == ["verify (ubuntu-24.04)", "verify (ubuntu-24.04-arm)"]
for job in jobs:
    assert job["head_sha"] == sha and job["conclusion"] == "success"
print(json.dumps(dict(branch=branch, commit=sha, url=data["html_url"],
    jobs=[{k:j[k] for k in ["id","name","conclusion","started_at","completed_at","steps"]} for j in jobs]), indent=2))
