"""Check compiled dependency sets and compare test names against the RS-T13 log."""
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


base = Path("docs/reports/evidence/RS-T14/baseline.log").read_text()
now = Path(sys.argv[1]).read_text()
for profile in ("", "--release "):
    original = cases(base, profile)
    assert original.total() == 79
    for features in ("", "--all-features "):
        original = cases(base, features + profile)
        assert original.total() == (99 if features else 79)
        current = cases(now, features + profile)
        assert not original - current, original - current
        print("V1 V42", features, profile, original.total(), "preserved,", current.total(), "passed")

default = packages("-p", "nos-platform")
assert f"default {len(default)} {sorted(default)}" in base.splitlines()
enabled = packages("-p", "nos-platform", "--features", "linux-access")
for name in ("nos-contract", "nos-model"):
    assert not any("netlink" in p for p in packages("-p", name, "--all-features"))
assert not any("netlink" in p for p in packages("--workspace","--exclude","nos-router"))
assert "rtnetlink v0.24.0" in packages("-p","nos-router")
assert not packages("-p","nos-contract")
assert "rtnetlink v0.24.0" in enabled and default < enabled
for label, libs in [("default", default), ("enabled", enabled), ("added", enabled-default)]:
    print(label, len(libs), sorted(libs))
print("PASS V3 V32")
for flags, linux in [((), False), (("route",), False), (("interface",), True),
                     (("interface", "route"), True), (("forwarding",), True)]:
    args = ["--features", ",".join(flags)] if flags else []
    libs = packages("-p", "nos-network", *args)
    print("network", flags, len(libs), sorted(libs))
    assert any("netlink" in p for p in libs) == linux
print("PASS V4")

for flag in ("client", "server", "interface", "route", "forwarding"):
    args = ["-p", "nos-management", "--features", flag]
    graph = subprocess.check_output(["cargo","tree","--locked","-e","normal,build",*args],text=True)
    network = "nos-network " in graph
    netlink = "rtnetlink " in graph
    assert network == (flag not in ("client", "server"))
    assert netlink == (flag in ("interface","forwarding"))
    if flag == "client":
        assert "nos-model " not in graph and "nos-platform " not in graph
    print("management", flag, "Network",network,"Netlink",netlink)
print("PASS Management selection")
