"""No comparison of ephemeral namespace identifiers or timer values."""
import json
import sys
from pathlib import Path

root = Path(sys.argv[1])


def read(tag):
    states = {}
    for line in (root/(tag+".diff")).read_text().splitlines():
        if line.startswith("DATA "):
            row = json.loads(line[5:])
            if row.get("case") == "diff":
                assert row["step"] not in states
                states[row["step"]] = row["state"]
    assert list(states) == "lan link12 initial add delete restore down up secondary modify revert foreign failed recovered".split()
    return states


a,b = read("A"),read("B")
for name in a:
    for field in ("version","rib_seen","route","fib","kernel","forwarding failures"):
        assert a[name][field] == b[name][field], (name,field,a[name][field],b[name][field])
    print("PASS",name,json.dumps(a[name],sort_keys=True))
