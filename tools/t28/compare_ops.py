import sys
from pathlib import Path

root=Path(sys.argv[1])
for kind in ["route","forwarding","version"]:
    def rows(tag):
        return [line for line in (root/(tag+".ops")).read_text().splitlines()
                if line.startswith("OPS "+kind+" ")]
    a,b=rows("A"),rows("B")
    assert a and a==b,(kind,a,b)
    if kind=="version":
        assert len(a)==14 and a[-1]=="OPS version 20"
    print("PASS",kind,len(a))
