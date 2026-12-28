"""Recheck four-reader contention only. Same arguments, 24 balanced ABBA blocks."""
from pathlib import Path
from statistics import median
import csv
import json
import subprocess
import sys

out = Path(__file__).parent
with (out/"contention.csv").open("w") as f:
    w = csv.writer(f,lineterminator="\n")
    w.writerow("case block position side writes_s reads_s elapsed_ns wait_ns held_ns p999_ns".split())
    for binary, case in [("metrics","P5-read"),("profile","P5-lock")]:
        sides = [[],[]]
        for block in range(25):
            for pos,i in enumerate([0,1,1,0] if block%2 else [1,0,0,1]):
                cmd = [Path(sys.argv[i+1])/binary,case,"100000","64","0"]
                raw = subprocess.check_output(cmd, text=True, timeout=60)
                write,read,_ = map(json.loads,raw.splitlines())
                assert write["op"]=="write" and read["op"]=="read"
                data = [write["rate_s"], read["rate_s"], write["elapsed_ns"],
                        write.get("wait_ns",""), write.get("held_ns",""), write["p999"]]
                w.writerow([case,block,pos,["before","after"][i],*data])
                if block:
                    sides[i].append(data)
        for name,rows in zip(["before","after"],sides):
            print(case,name,len(rows),"median",*[median(c) if c[0]!="" else "-" for c in zip(*rows)])
            ordered=sorted(rows)
            for label,part in [("slow",ordered[:12]),("fast",ordered[-12:])]:
                print(label,"quartile medians",*[median(c) if c[0]!="" else "-" for c in zip(*part)])
