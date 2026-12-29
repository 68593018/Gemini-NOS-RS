"""Check compiled dependency sets and compare test names against the RS-T8 log."""
from collections import Counter
from pathlib import Path
import re
import subprocess
import sys


def packages(*args):
    output = subprocess.check_output(
        ["cargo", "tree", "--locked", "--prefix", "none", "--edges", "normal,build", *args],
        text=True,
    )
    return {" ".join(line.split()[:2]) for line in output.splitlines()
            if not line.startswith("nos-")}


def cases(log, flags):
    command = f"cargo test --workspace {flags}--locked"
    block = next(part for part in log.split("\n$ ") if part.splitlines()[0].endswith(command))
    assert "PASS timeout" in block, command
    return Counter(re.findall(r"^test (.+) \.\.\. ok$", block, re.M))


base = Path("docs/reports/evidence/RS-T10/baseline.log").read_text()
now = Path(sys.argv[1]).read_text()
for profile in ("", "--release "):
    original = cases(base, profile)
    assert original.total() == 79
    for features in ("", "--all-features "):
        original = cases(base, features + profile)
        assert original.total() == (84 if features else 79)
        current = cases(now, features + profile)
        assert not original - current, original - current
        print("V1 V37", features, profile, original.total(), "preserved,", current.total(), "passed")

default = packages("-p", "nos-platform")
enabled = packages("-p", "nos-platform", "--features", "linux-access")
for name in ("nos-contract", "nos-model"):
    assert not any("netlink" in p for p in packages("-p", name, "--all-features"))
assert not any("netlink" in p for p in packages("--workspace"))
assert "rtnetlink v0.24.0" in enabled and default < enabled
for label, libs in [("default", default), ("enabled", enabled), ("added", enabled-default)]:
    print(label, len(libs), sorted(libs))
print("PASS V3 V32")
