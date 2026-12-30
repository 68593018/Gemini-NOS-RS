"""Offline evidence checks. Optional final receipt binds the matrix to the pushed commit."""

import json
import re
import subprocess as sp
import sys
import tempfile
from pathlib import Path

root = Path("docs/reports/evidence/RS-T30")
e = root / "R2"


def git(*args):
    return sp.check_output(["git", *args], text=True).strip()


def receipt(path, sha):
    data = json.loads(path.read_text())
    assert data["branch"] == "rs-t30" and data["commit"] == sha
    assert sorted(j["name"] for j in data["jobs"]) == [
        "verify (ubuntu-24.04)",
        "verify (ubuntu-24.04-arm)",
    ]
    assert all(j["conclusion"] == "success" for j in data["jobs"])
    return data["url"].split("/")[-1]


for folder in [root, e]:
    sp.run(["sha256sum", "--quiet", "-c", "SHA256SUMS"], cwd=folder, check=True)
sp.run(["sha256sum", "--quiet", "-c", root / "R1-SHA256SUMS"], check=True)
assert (
    receipt(e / "r1.json", "e400027314f8b75620f2e8592feb4a2979bed679") == "52831406436"
)
assert (
    receipt(e / "verified.json", "714716c0f65b67212e07ef01f5c3016ebf1895fc")
    == "52859164724"
)
assert set(
    git(
        "diff",
        "--name-only",
        "7eee16ea",
        "HEAD",
        "--",
        "crates",
        "products",
        "Cargo.toml",
        "Cargo.lock",
    ).splitlines()
) == {
    "crates/platform/src/linux/route.rs",
    *(
        "crates/router/forwarding/src/" + file + ".rs"
        for file in ("lib", "kernel", "lifecycle")
    ),
}
assert not git(
    "diff",
    "--name-only",
    "714716c",
    "HEAD",
    "--",
    "crates",
    "products",
    "Cargo.lock",
    "Cargo.toml",
)
with tempfile.TemporaryDirectory() as temp:
    d = Path(temp)
    sp.run(["tar", "xzf", e / "raw.tar.gz", "-C", d], check=True)
    sp.run(
        [sys.executable, "tools/t30/r2/stats.py", d, d / "csv"],
        check=True,
        stdout=sp.DEVNULL,
    )
    for name in ("memory", "timing", "cold", "structure"):
        assert (d / f"csv/{name}.csv").read_bytes() == (e / f"{name}.csv").read_bytes()
    assert (d / "direct").read_text().endswith("PASS\n")
    assert "test lifecycle::r2_ack ... ok" in (d / "ack").read_text()
    assert "PASS cold coexistence" in (d / "recovery").read_text()
    assert (d / "replayed").read_text().endswith("PASS 304242 1000\n")

    def trace(f):
        return [
            x
            for x in (d / f).read_text().splitlines()
            if x.startswith(("EVENT ", "CHECK "))
        ]

    assert trace("diff") == trace("replayed")
    assert len((d / "regression/history/results").read_text().splitlines()) == 21
    assert (d / "regression/result").read_text().strip() == "PASS"
    sp.run(
        [sys.executable, "-B", "tools/t29/stability.py", d],
        check=True,
        stdout=sp.DEVNULL,
    )
matrix = Path("docs/reports/RS-T30-verification.md").read_text()
assert re.findall(
    r"^\|V(\d+)\|[^|]+\|(?:PASS|FAIL|NOT VERIFIED)\|", matrix, re.MULTILINE
) == list(map(str, range(1, 57)))
if len(sys.argv) > 1:
    bundle = Path(sys.argv[1])
    sha = git("rev-parse", "HEAD")
    ci = receipt(bundle / "final.json", sha)
    assert set((bundle / "remote").read_text().splitlines()) == {
        "7eee16ea89664bde3ec6beea6252bd94f951bf63\trefs/heads/main",
        sha + "\trefs/heads/rs-t30",
    }
    assert not git("status", "--porcelain")
    for i in [51, 52, 55, 56]:
        matrix = re.sub(
            rf"^\|V{i}\|([^|]+)\|[^|]+\|.*$",
            rf"|V{i}|\1|PASS|交付复核 {sha}，remote、final.json 与 Verify {ci}|",
            matrix,
            flags=re.MULTILINE,
        )
    matrix = matrix.replace("# RS-T30 验收矩阵", f"# RS-T30 验收矩阵 · 交付复核 {ci}")
print(matrix, end="")
