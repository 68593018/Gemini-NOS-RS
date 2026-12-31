"""Bind the checked-out T36 archive to its GitHub push without a self-referential commit."""

import argparse
import json
import subprocess
import urllib.request
from pathlib import Path

BASE = "4144e1c8c80417d9f020f23d11f9a0985faf8c2b"
REPO = "68593018/Gemini-NOS-RS"
ROOT = Path(__file__).resolve().parents[2]
REPORTS = ROOT / "docs/reports"
EVIDENCE = REPORTS / "evidence/RS-T36"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", type=int)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    head = git("rev-parse", "HEAD")
    require(not git("status", "--porcelain"), "working tree is dirty")
    require(git("rev-parse", "HEAD^") == BASE, "unexpected T36 parent")
    ref = "refs/heads/rs-t36"
    require(git("ls-remote", "origin", ref) == f"{head}\t{ref}", "remote mismatch")
    for cwd, name in [(ROOT, "inputs.sha256"), (EVIDENCE, "SHA256SUMS")]:
        subprocess.run(["sha256sum", "--quiet", "-c", EVIDENCE / name], cwd=cwd, check=True)

    url = f"https://api.github.com/repos/{REPO}/actions/runs/{args.run}"

    def fetch(path):
        with urllib.request.urlopen(url + path, timeout=30) as response:
            return json.load(response)

    run = fetch("")
    for field, expected in {
        "id": args.run, "head_branch": "rs-t36", "head_sha": head, "event": "push",
        "path": ".github/workflows/verify.yml", "conclusion": "success",
    }.items():
        require(run[field] == expected, f"unexpected {field} = {run[field]}")
    jobs = fetch("/jobs")["jobs"]
    require(len(jobs) == 2, "expected two jobs")
    matrix = (REPORTS / "RS-T36-verification.md").read_text().splitlines()
    matrix[2] = f"最终版本 [{head}]({run['html_url']})，基线 {BASE}。历史结论保持。"
    for number, runner in [(29, "ubuntu-24.04-arm"), (30, "ubuntu-24.04")]:
        job, = [j for j in jobs if j["name"] == f"verify ({runner})"]
        require(job["head_sha"] == head and job["conclusion"] == "success", runner)
        index = next(i for i, line in enumerate(matrix) if line.startswith(f"|V{number}|"))
        matrix[index] = (
            f"|V{number}|{runner}|同提交 push Verify|{args.run}|"
            f"[作业 {job['id']}]({job['html_url']})|PASS|"
        )
    require(matrix[-1].startswith("|V32|"), "matrix layout changed")
    matrix[-1] = f"|V32|最终归档|ls-remote、SHA256|远端与本地相同，校验通过|{head}|PASS|"
    base = f"https://github.com/{REPO}/blob/{head}/docs/reports/"
    text = "\n".join(matrix).replace("](RS-", f"]({base}RS-").replace("](evidence/", f"]({base}evidence/")
    text = text.replace("](../", f"]({base.removesuffix('reports/')}")
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "RS-T36-verification.md").write_text(text + "\n")
    (args.output / "RS-T36-receipt.json").write_text(json.dumps(
        {"head": head, "base": BASE, "run": run, "jobs": jobs}, indent=2
    ) + "\n")
    print(head, args.run, text.count("|PASS|"), text.count("|NOT VERIFIED|"))


if __name__ == "__main__":
    main()
