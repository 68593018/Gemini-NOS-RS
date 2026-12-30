"""Use two Release directories built with the same flags. Run in a Linux test VM."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess as sp
import sys

import nos_lab
from perf_lab import R, check_routes, emit, interfaces, query, ready, resources, sandbox, seed, start
from runtime_lab import configure

before, after = [Path(p).resolve() for p in sys.argv[1:3]]


def select(path):
    nos_lab.ROUTER = path/"nos-router"
    nos_lab.CLIENT = path/"nos-cli"
    print("release", path, flush=True)


def compatibility(output):
    with sandbox() as lab:
        select(before)
        seed(lab, 3)
        image = lab.file(R, "bin").read_bytes()
        output.write_bytes(image)
        print("RS-T16 save", len(image), hashlib.sha256(image).hexdigest())
        configs = []
        for path in (before, after):
            select(path)
            if path==after and (path/"nos-startup-convert").is_file():
                file=lab.file(R,"bin")
                file.rename(lab.file(R,"legacy"))
                sp.run([path/"nos-startup-convert",lab.file(R,"legacy"),file],check=True)
                assert lab.file(R,"legacy").read_bytes()==image
                image=file.read_bytes()
            lab.start(R)
            ready(lab, 3)
            check_routes(lab, 3)
            config = lab.cli(R, "show running-config")
            assert "interface link12" in config and "ip route 198.18.0.2/32" in config
            configs.append(config)
            print(config, lab.cli(R, "show startup-config"), lab.log(R), sep="\n")
            lab.stop(R)
            assert image == lab.file(R, "bin").read_bytes()
        assert sorted(configs[0].splitlines()) == sorted(configs[1].splitlines())
        print("PASS identical version and config, RIB/FIB and kernel checked")


def memory(path, trial):
    for n in (10000, 100000):
        for case, sub in (("P1-batch", "1"), ("P5-read", "0")):
            raw = sp.check_output([path/"examples/core-bench", case, str(n), "64", sub])
            for row in raw.splitlines():
                emit(case=case, n=n, trial=trial, **json.loads(row))
    for n in (1000, 10000):
        raw = sp.check_output([path/"examples/route-scale"], text=True,
                              env=os.environ | {"T15_STATIC": str(n), "T15_DIRECT": "1"})
        assert "PASS V39" in raw
        print(raw)
        emit(case="route", n=n, trial=trial,
             **{k: int(v) for k, v in re.findall(r"^(\w+) us=(\d+)", raw, re.M)})


def product(trial):
    interfaces([100], 0, False)
    for n in (1000, 10000):
        with sandbox() as lab:
            seed(lab, n)
            meta = dict(n=n, trial=trial)
            start(lab, n, meta, 0.05)
            if n == 10000:
                for cmd in ("show ip route", "show ip fib"):
                    query(lab, meta, cmd+" 198.18.0.0/32", 1, 20)
                    query(lab, meta, cmd, 1, 5)
            lab.stop(R)
            assert not lab.ip(R, "route show proto 242")


def cycles():
    for mode in ("current", "2"):
        configure(mode)
        with sandbox() as lab:
            for trial in range(50):
                for path in (before, after):
                    select(path)
                    lab.start(R)
                    ready(lab, 0)
                    stats = resources(lab)
                    lab.stop(R)
                    log = lab.log(R)
                    assert "runtime_shutdown=complete" in log and log.count("stopped ") == 4
                    assert not lab.pid(R) and not lab.ip(R, "route show proto 242")
                    emit(case="cycle", trial=trial, mode=mode, log=log, **stats)


if __name__ == "__main__":
    case = sys.argv[3]
    if case == "startup":
        compatibility(Path(sys.argv[4]))
    elif case == "cycles":
        cycles()
    else:
        assert case in ("memory", "product")
        for i in range(int(sys.argv[4])):
            for directory in (before, after):
                select(directory)
                if case == "memory":
                    memory(directory, i)
                else:
                    product(i)
