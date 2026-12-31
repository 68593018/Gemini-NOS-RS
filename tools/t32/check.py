"""Check the release receipt and recompute statistics from the archived lab runs."""
import json
from pathlib import Path
import subprocess as sp
import sys

root=Path(sys.argv[1])
final=root/"final"
history=root/"history"
def check(path,*markers):
    text=path.read_text()
    assert "Traceback (most recent call last)" not in text,path
    for marker in markers:
        assert marker in text,(path,marker)

check(final/"compat","PASS A 39","PASS B 39","PASS unchanged Running from A Startup")
check(final/"functional","PASS four isolated","PASS interactive TAB")
check(final/"examples","PASS target/t32/example0.rs","PASS target/t32/example1.rs")
check(final/"units","3 passed; 0 failed")
check(final/"diff-fwd","PASS 304242 1000")
check(final/"ack","r2_ack ... ok")
check(final/"replay","PASS 511","incremental_replay ... ok")
for case in ("diff","replay-if"):
    check(final/case,"PASS 314242 500")
check(final/"association","PASS recreation","PASS unrelated","PASS alternate")
check(final/"additional","PASS")
check(final/"t27","PASS")
check(root/"boundary","PASS")
check(history/"verify.log","Verification complete")
lines=(history/"results").read_text().splitlines()
assert len(set(lines))==21 and all(x.startswith("PASS ") for x in lines)
for name in ("delete","add","modify"):
    rows=[json.loads(s[5:]) for s in (final/"scale").read_text().splitlines() if s.startswith("DATA ")]
    assert any(r.get("case")==name and r["n"]==10000 and r["confirmed"]>=r["fib"] for r in rows)
for program,source,target in [("tools/t29/stability.py",final,final/"stability.md"),
                              ("tools/t32/stats.py",root,root/"performance.csv")]:
    out=sp.check_output([sys.executable,"-B",program,source])
    assert out==target.read_bytes(),target
print("PASS migration, isolation, examples, incremental replay, history, stability and A/B")
