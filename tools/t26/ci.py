"""Collect receipts and extract native CSVs from authenticated job logs or artifacts."""
import json
from pathlib import Path
import re
import subprocess as sp
import sys

out, run, sha = sys.argv[1:]
out = Path(out)
base = "6825b0015cd94ca8fb52a2b1b67381f83ebfde8a"
for run_id, branch, head, filename in (
    ("52684113039", "rs-t25", base, "base"),
    ("52688827682", "main", base, "main"),
    (run, "rs-t26", sha, "rs-t26"),
):
    data = sp.check_output(["python3", "tools/t23/ci.py", run_id, branch, head])
    (out / f"{filename}.json").write_bytes(data)
for job in json.loads(data)["jobs"]:
    folder = out / ("arm64" if "-arm" in job["name"] else "x86_64")
    folder.mkdir(exist_ok=True)
    ident = str(job["id"])
    # Alternatively place job-id, t26/raw.csv and pair.csv from the matching
    # verification artifact under each architecture before invoking this.
    if not (folder / "job-id").exists() or (folder / "job-id").read_text().strip() != ident:
        logs = sp.check_output(["gh", "api",
            f"repos/68593018/Gemini-NOS-RS/actions/jobs/{ident}/logs"], text=True)
        section = logs.split("scripts/t26.sh check")[-1]
        for name, pattern in (("raw", r"(?:BENCH|DISK),[^\r\n]+"),
                              ("pair", r"\d,t2[56],[a-z_0-9-]+,\d+")):
            (folder / (name + ".csv")).write_text("\n".join(re.findall(pattern, section)) + "\n")
        (folder / "job-id").write_text(ident + "\n")
    sp.run(["python3", "tools/t26/stats.py", folder], check=True)
