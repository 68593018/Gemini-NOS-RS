"""Build isolated selections and verify the exact local normal/build closure."""
from pathlib import Path
import re
import subprocess as sp
import sys

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
contract = {"contract"}
platform = contract | {"platform"}
interface = platform | {"model-interface", "interface"}
route = platform | {"model-interface", "model-route", "route"}
forwarding = route | {"model-forwarding", "forwarding"}
management = {"management"}
full = forwarding | interface | management
for package, feature, expected in [
    ("contract", "", contract),
    ("platform", "", platform),
    ("platform", "linux-access", platform),
    ("model-interface", "", contract | {"model-interface"}),
    ("model-route", "", contract | {"model-route"}),
    ("model-forwarding", "", contract | {"model-route", "model-forwarding"}),
    ("interface", "", interface),
    ("route", "", route),
    ("forwarding", "", forwarding),
    ("management", "client", management),
    ("management", "server", management | platform),
    ("management", "interface", management | interface),
    ("management", "route", management | route),
    ("management", "forwarding", management | forwarding),
    ("management", "interface,route,forwarding", full),
    ("router", "", full | {"router"}),
]:
    if package == "router" or (package == "management" and feature != "client"):
        expected = expected | {"cli-spec"}
    args = ["--locked", "-p", "nos-"+package]
    if feature:
        args.extend(["--features", feature])
    tree = sp.check_output(["cargo", "tree", "-e", "normal,build", *args], text=True)
    (out/(package+("-"+feature if feature else "")+".tree")).write_text(tree)
    actual = set(re.findall(r"\bnos-([a-z-]+) v", tree))
    assert actual == expected, (args, actual ^ expected)
    assert ("rtnetlink v" in tree) == (feature == "linux-access" or
                                     bool(actual & {"interface", "forwarding"}))
    if feature == "client":
        args.extend(["--bin", "nos-cli"])
    print("cargo build", *args, flush=True)
    sp.run(["cargo", "build", *args], check=True)
    print("PASS", sorted(actual), flush=True)
