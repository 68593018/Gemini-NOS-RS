"""Flatten Linux observations without discarding trial zero or nested samples."""

import csv
import json
import sys
from pathlib import Path

root = Path(sys.argv[1])
out = csv.writer(sys.stdout, lineterminator="\n")
out.writerow(["source", "line", "unix_s", "trial", "mode", "case", "record"])
for path in [
    *sorted((root / "linux").iterdir()),
    *(
        root / name
        for name in (
            "aba",
            "diagnostic",
            "parse",
            "pause",
            "peaks",
            "soak-current",
            "soak-2",
        )
    ),
]:
    for i, line in enumerate(path.read_text().splitlines(), 1):
        if line.startswith("DATA "):
            r = json.loads(line[5:])
            out.writerow(
                [
                    path.relative_to(root),
                    i,
                    r["at"],
                    r.get("trial"),
                    r.get("mode"),
                    r.get("kind", r.get("case")),
                    line[5:],
                ]
            )
