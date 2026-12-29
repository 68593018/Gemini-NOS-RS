"""Compare the 102 RS-T16 names and multiplicities across each build."""
from collections import Counter
from pathlib import Path
import re

root = Path(__file__).parent
baseline = re.findall(r"^test (.+) \.\.\. ok$", (root/"before/build").read_text(), re.M)
assert len(baseline) == 102
now = (root/"verify.log").read_text()
for features in ("", "--all-features "):
    for profile in ("", "--release "):
        command = f"cargo test --workspace {features}{profile}--locked"
        block = next(part for part in now.split("\n$ ") if part.splitlines()[0].endswith(command))
        assert "PASS timeout" in block
        mapped = []
        for line in block.splitlines():
            if "Running " in line:
                target = re.search(r"/nos_(\w+)-", line)
                package = target[1] if target else ""
            if match := re.fullmatch(r"test (.+) \.\.\. ok", line):
                case = match[1]
                domain = package.removeprefix("model_")
                if domain in ("interface", "route", "forwarding"):
                    original = (domain+"::"+case).replace("forwarding::lifecycle::", "route::forwarding_tests::")
                    if features and profile:
                        print(original, "->", "nos-"+package.replace("_", "-"), case)
                    case = original
                mapped.append(case)
        assert Counter(baseline) == Counter(mapped)
        print("PASS", command, len(mapped))
