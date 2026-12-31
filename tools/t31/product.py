"""Use the existing product fixtures with explicit T31 executables."""

import sys
from pathlib import Path

import lab as m
import network
import links


def select(tag):
    m.nos_lab.ROUTER = Path("target/t31", tag, "nos-router").resolve(strict=True)


m.select = links.select = network.select = select
mode, tag, n, i = sys.argv[1:]
select(tag)
if mode == "links":
    transition = links.transition

    def record(lab, *args):
        offset = len(lab.log(m.R))
        transition(lab, *args)
        if tag.endswith("-trace"):
            print("TRACE", args[0], lab.log(m.R)[offset:], "ENDTRACE")

    links.transition = record
    links.run(tag, int(n), int(i))
elif mode == "normal":
    m.run(tag, int(n), int(i))
else:
    network.exercise(tag, int(n), 0, int(i))
