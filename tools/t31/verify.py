"""Offline reproduction from the checked-in evidence. Known failure must remain visible."""

import json
import re
import subprocess as sp
import sys
import tarfile
import tempfile
from pathlib import Path

reports = Path("docs/reports")
archive = reports / "evidence/RS-T31"
sp.run(["sha256sum", "-c", "SHA256SUMS"], cwd=archive, check=True)
ci = json.loads((archive / "ci.json").read_text())
assert ci["branch"] == "rs-t31" and ci["commit"].startswith("1c8aad97")
assert sorted(x["name"] for x in ci["jobs"]) == [
    "verify (ubuntu-24.04)",
    "verify (ubuntu-24.04-arm)",
]
assert all(x["conclusion"] == "success" for x in ci["jobs"])
assert not sp.check_output(
    [
        "git",
        "diff",
        "--name-only",
        ci["commit"],
        "HEAD",
        "--",
        "crates",
        "products",
        "Cargo.toml",
        "Cargo.lock",
        ".github",
    ]
)
with tempfile.TemporaryDirectory() as scratch:
    out = Path(scratch)
    raw = out / "raw"
    with tarfile.open(archive / "raw.tar.gz") as t:
        t.extractall(raw, filter="data")
    sp.run([sys.executable, "-B", "tools/t31/stats.py", raw, out], check=True)
    for f in ["timing.csv", "structure.csv"]:
        assert (out / f).read_bytes() == (archive / f).read_bytes()
    sp.run(
        [sys.executable, "-B", "tools/t29/stability.py", raw / "final"],
        check=True,
        stdout=sp.DEVNULL,
    )
    events = []
    for name in ("diff", "replayed"):
        log = (raw / name).read_text()
        assert "PASS 314242 500" in log and log.count("\nCHECK ") == 500
        events.append(re.findall("^EVENT (.*)$", log, re.M))
    assert events[0] == events[1] and len(events[0]) == 500
    for name in ("renumber", "renumber-A"):
        log = (raw / name).read_text()
        assert "192.168.3.0/24 Static via 10.0.12.2" in log
        assert "192.168.3.0/24" not in log.split("KERNEL 5 ")[1].split("r1 stopped")[0]
        assert "AssertionError" in log
    assert "PASS alternate" in (raw / "association").read_text()
    assert "PASS unrelated" in (raw / "association").read_text()
    assert (raw / "unknown").read_text().endswith("PASS\n")
    assert len((raw / "regression/history/results").read_text().splitlines()) == 21
    assert (raw / "regression/result").read_text().strip() == "PASS"
matrix = (reports / "RS-T31-verification.md").read_text()
assert re.findall(
    r"^\|V(\d+)\|.*\|(?:PASS|FAIL|NOT VERIFIED)\|$", matrix, re.M
) == list(map(str, range(1, 57)))
print("Evidence reproduced. V32 remains FAIL.")
