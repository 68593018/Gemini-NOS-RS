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
    # Account for the crate root replacing the original domain module.
    prefixes = {"interface": "interface", "route": "route", "forwarding": "forwarding"}
    result = Counter()
    prefix = ""
    for line in block.splitlines():
        if "Running " in line:
            target = re.search(r"/nos_(?:model_)?(\w+)-", line)
            prefix = prefixes.get(target[1], "") if target else ""
        if test := re.fullmatch(r"test (.+) \.\.\. ok", line):
            name = prefix+"::"+test[1] if prefix else test[1]
            # T32 moved this exact test with the CLI handler to nos-forwarding.
            if name == "forwarding::cli::tests::separate_application_and_withdrawal_errors":
                name = "cli::forwarding::tests::separate_application_and_withdrawal_errors"
            # RS-T27 retires Snapshot and the consuming whole-model Transaction.
            # Match both generations to the same two compile-fail contracts.
            for api,contract in [
                ("config::Snapshot<C>::value", "immutable-running"),
                ("config::tables::transaction::Running<'_>::with_entry", "immutable-running"),
                ("config::Transaction<C>::edit", "consumed-candidate"),
                ("config::tables::Candidate::cancel", "consumed-candidate"),
            ]:
                if f" - {api} (line " in name and name.endswith(" - compile fail"):
                    name = "config-contract:" + contract
                    break
            result[name.replace("forwarding::lifecycle::", "route::forwarding_tests::")] += 1
    return result


base = Path("docs/reports/evidence/RS-T14/baseline.log").read_text()
m2 = Path("docs/reports/evidence/RS-T16/verify.log").read_text()
now = Path(sys.argv[1]).read_text()
for profile in ("", "--release "):
    original = cases(base, profile)
    assert original.total() == 79
    for features in ("", "--all-features "):
        original = cases(base, features + profile)
        assert original.total() == (99 if features else 79)
        current = cases(now, features + profile)
        required = cases(m2, "--all-features " + profile)
        assert required.total() == 102
        assert not required - current, required - current
        assert not original - current, original - current
        print("V1 V42", features, profile, original.total(), "preserved,", current.total(), "passed")

default = packages("-p", "nos-platform")
assert f"default {len(default)} {sorted(default)}" in base.splitlines()
enabled = packages("-p", "nos-platform", "--features", "linux-access")
for name in ("nos-contract", "nos-model-interface", "nos-model-route", "nos-model-forwarding"):
    assert not any("netlink" in p for p in packages("-p", name, "--all-features"))
assert not any("netlink" in p for p in packages("--workspace","--exclude","nos-router","--exclude","nos-interface","--exclude","nos-forwarding"))
assert "rtnetlink v0.24.0" in packages("-p","nos-router")
assert not packages("-p","nos-contract")
assert "rtnetlink v0.24.0" in enabled and default < enabled
for label, libs in [("default", default), ("enabled", enabled), ("added", enabled-default)]:
    print(label, len(libs), sorted(libs))
print("PASS V3 V32")
for domain in ("interface", "route", "forwarding"):
    libs = packages("-p", "nos-"+domain)
    print(domain, len(libs), sorted(libs))
    assert any("netlink" in p for p in libs) == (domain != "route")
print("PASS V4")

for flag in ("client", "server", "interface", "route", "forwarding"):
    args = ["-p", "nos-management", "--features", flag]
    graph = subprocess.check_output(["cargo","tree","--locked","-e","normal,build",*args],text=True)
    network = any("nos-"+d+" " in graph for d in ("interface", "route", "forwarding"))
    netlink = "rtnetlink " in graph
    assert network == (flag not in ("client", "server"))
    assert netlink == (flag in ("interface","forwarding"))
    if flag == "client":
        assert "nos-model-" not in graph and "nos-platform " not in graph
    print("management", flag, "Network",network,"Netlink",netlink)
print("PASS Management selection")
