"""Isolate version changes when peer carrier toggles during initial configuration."""
import sys
from lab import select
from runtime_lab import configure
from perf_lab import sandbox, R, emit, ready
from verify_router import configuration, initial
import re

configure("current")
for tag in ("A","B"):
    select(tag)
    for trial in range(int(sys.argv[1])):
        with sandbox() as lab:
            initial(lab)
            status=lab.cli(R,"show ip route")
            emit(case="unsynchronized",tag=tag,trial=trial,status=status,
                 version=int(re.search(r"version=(\d+)",status)[1]))
    with sandbox() as lab:
        lab.ip("r2","link set link21 up")
        lab.start(R)
        lab.cli(R,configuration(R)+"\ncommit")
        for step,count,version in [("initial",1,3),("down",0,5),("up",1,7)]:
            if step!="initial":
                lab.ip("r2","link set link21 "+step)
            ready(lab,count)
            text=lab.cli(R,"show ip route")
            emit(case="carrier",tag=tag,step=step,status=text)
            assert f"version={version} " in text
