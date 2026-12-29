"""Count each test exactly once within its own Cargo invocation."""
from pathlib import Path
import csv
import re
import sys


def tally(path):
    for block in path.read_text().split("\n$ ")[1:]:
        cmd = block.splitlines()[0]
        if "cargo test " not in cmd:
            continue
        assert "PASS "+cmd in block, cmd
        group = None
        counts = dict(unit=0, integration=0, doc=0)
        ignored = 0
        for line in block.splitlines()[1:]:
            if "Running unittests " in line:
                group="unit"
            elif "Running tests/" in line:
                group="integration"
            elif "Doc-tests " in line:
                group="doc"
            if match:=re.match(r"test result: ok. (\d+) passed; 0 failed; (\d+) ignored;",line):
                counts[group]+=int(match[1])
                ignored+=int(match[2])
        total=sum(counts.values())
        assert total==len(re.findall(r"^test .+ \.\.\. ok$",block,re.M)),cmd
        yield [path.name,cmd,*counts.values(),total,ignored]


if __name__=="__main__":
    writer=csv.writer(sys.stdout,lineterminator="\n")
    writer.writerow(["source","command","unit","integration","doc","passed","ignored"])
    for name in sys.argv[1:]:
        writer.writerows(tally(Path(name)))
