"""Bind the delivery matrix to a clean checkout after the final push."""

import json
import re
import subprocess as sp
import sys
from pathlib import Path


def git(*args):
    return sp.check_output(["git", *args], text=True).strip()


bundle = Path(sys.argv[1])
head = git("rev-parse", "HEAD")
assert git("branch", "--show-current") == "rs-t31"
assert not git("status", "--porcelain")
refs = git("ls-remote", "origin", "refs/heads/main", "refs/heads/rs-t31")
assert set(refs.splitlines()) == {
    "53344841b1c8fcada1c968bb147e45391089d7d6\trefs/heads/main",
    head + "\trefs/heads/rs-t31",
}
(bundle / "refs").write_text(refs + "\n")
(bundle / "workspace").write_text(
    git("status", "--short", "--branch") + "\n" + head + "\n"
)
ci = json.loads((bundle / "final.json").read_text())
assert ci["branch"] == "rs-t31" and ci["commit"] == head
assert sorted(x["name"] for x in ci["jobs"]) == [
    "verify (ubuntu-24.04)",
    "verify (ubuntu-24.04-arm)",
]
assert all(x["conclusion"] == "success" for x in ci["jobs"])
text = Path("docs/reports/RS-T31-verification.md").read_text()
text = re.sub(
    r"^\|V56\|.*$",
    f"|V56|交付提交、双架构和工作区|ls-remote、git status、核验 CI|{head} [Verify]({ci['url']}) 双架构通过|refs、workspace、final.json|PASS|",
    text,
    flags=re.M,
)
print(text, end="")
