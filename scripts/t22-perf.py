"""One warm-up, mirrored order and three formal rounds. Per-process CPU includes setup."""
import csv
import resource
import subprocess as sp
import sys
from pathlib import Path
from time import monotonic

out = Path(sys.argv[1])
phase = sys.argv[2]


def cases():
    if phase == "single":
        for n in (1000,10000,100000,1000000):
            for mode in ("hash16","tree","v4","v6"):
                yield "base",mode,n
        for mode in ("hash64","hash128","hash256"):
            yield "base",mode,100000
        yield "base","fixed",50000
        yield "base","dispatch",1000000
    elif phase == "pages":
        for mode in ("ord","prefix"):
            for build in ("base","last"):
                yield build,mode,1000000
    elif phase in ("load","idle"):
        for n in (1000,10000,100000,1000000):
            for op in ("borrow","copy"):
                yield "profile","load",n,"sync",op
        for backend in ("hash","tree","trie"):
            for readers in (1,4,8,16):
                yield "profile","load",readers,backend,"exact"
                if backend=="trie":
                    yield "profile","load",readers,backend,"lpm"
            for readers,op in [(0,"ack"),(4,"mixed"),(1,"resync")]:
                yield "profile","load",readers,backend,op
            if backend!="hash":
                for size in (64,128,256,1024):
                    yield "profile","load",4,backend,"page"+str(size)
                    if backend=="trie":
                        yield "profile","load",4,backend,"sub"+str(size)
                yield "profile","load",4,backend,"slow64"
    elif phase=="repeat":
        for backend in ("tree","trie"):
            for op in ("page64","page1024"):
                for variant in ("profile","profile-last","profile-last","profile"):
                    yield variant,"load",4,backend,op
        for n in (1,4,8,16):
            yield "profile","load",n,"hash","exact"
    else:
        raise ValueError(phase)


with (out/f"{phase}.csv").open("w") as f:
    writer=csv.writer(f,lineterminator="\n")
    for trial in range(4):
        order = -1 if trial%2 else 1
        if phase=="idle":
            order *= -1
        for build,mode,n,*rest in list(cases())[::order]:
            if phase=="repeat" and trial%2:
                build={"profile":"profile-last","profile-last":"profile"}[build] if rest[0]!="hash" else build
            args=["target/t22-"+build,mode,str(n),*rest,"reverse" if trial%2 else "forward"]
            print(trial,*args,flush=True)
            before=resource.getrusage(resource.RUSAGE_CHILDREN)
            start=monotonic()
            rows=sp.check_output(args,text=True,timeout=240).splitlines()
            wall=monotonic()-start
            after=resource.getrusage(resource.RUSAGE_CHILDREN)
            cpu=after.ru_utime+after.ru_stime-before.ru_utime-before.ru_stime
            for row in rows:
                writer.writerow([trial,build,mode,n,*rest,round(wall,6),round(cpu,6),*row.split(",")])
            f.flush()
