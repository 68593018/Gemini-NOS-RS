"""Run as root on Linux. Probes target only the disposable product PID."""
from contextlib import contextmanager, nullcontext
import os
from pathlib import Path
import signal
import subprocess as sp
import sys
from runtime_lab import (R, configure, sandbox, emit, seed, wait, ready, resources,
                         connect, frame, call, routes)


@contextmanager
def at_entry(proc, case):
    # Request TERM at probe entry. No product test hooks.
    binary = f"/proc/{proc.pid}/exe"
    names = sp.check_output(["nm", binary], text=True).splitlines()
    fragments = ("nos_platform6config", "E6commit") if case == "commit" else (
        "nos_network9interface", "10invalidate")
    symbol, = [line.split()[-1] for line in names if all(f in line for f in fragments)
               and "closure" not in line and "send_if_modified" not in line]
    target = ("kprobe:fib_table_insert" if case == "routes" else
              f"uprobe:{os.readlink(binary)}:{symbol}")
    script = f'''
BEGIN {{ printf("armed\\n"); }}
{target} /pid == {proc.pid}/ {{
    printf("trigger pid=%d tid=%d ns=%llu\\n", pid, tid, nsecs);
    signal("SIGTERM");
    exit();
}}'''
    with sp.Popen(["bpftrace", "-q", "-B", "none", "--unsafe", "-p", str(proc.pid),
                   "-e", script], stdout=sp.PIPE, text=True) as probe:
        try:
            assert probe.stdout.readline().strip() == "armed"
            yield
            output = probe.communicate(timeout=15)[0]
            assert probe.returncode == 0 and f"trigger pid={proc.pid} " in output, output
            emit(case=case, trigger=output, probe=target)
        finally:
            if probe.poll() is None:
                probe.terminate()


def flood(lab, proc):
    proc.send_signal(signal.SIGSTOP)
    try:
        wait(lambda: Path(f"/proc/{proc.pid}/status").read_text().split("State:")[1].strip().startswith("T"))
        sp.run(["ip", "-n", lab.ns[R], "-batch", "-"], check=True, text=True,
               input="".join(f"link set flood mtu {1400+i%2}\n" for i in range(4096)))
    finally:
        proc.send_signal(signal.SIGCONT)


def run(mode, rounds):
    configure(mode)
    with sandbox() as lab:
        seed(lab, 1000)
        lab.ip(R, "link add flood type dummy")
        for i in range(rounds):
            case = ("commit", "loss", "routes")[i] if i < 3 else (
                "session", "idle", "save", "interrupt", "session")[i%5]
            lab.start(R)
            proc = lab.children[R]
            sig = signal.SIGINT if case == "interrupt" else signal.SIGTERM
            ready(lab, 1000)
            before = resources(lab)
            with (nullcontext() if case in ("idle", "interrupt") else connect(lab.file(R, "sock"))) as cli:
                if case == "session":
                    call(cli, "show version")
                if case in ("commit", "loss", "routes"):
                    if case != "loss":
                        call(cli, "configure terminal")
                        for line in routes(1000, 1100).splitlines():
                            call(cli, line)
                    with at_entry(proc, case):
                        if case != "loss":
                            cli.sendall(frame("commit"))
                        else:
                            flood(lab, proc)
                else:
                    if case == "save":
                        cli.sendall(frame("save"))
                    proc.send_signal(sig)
                assert proc.wait(timeout=60) == 0, lab.log(R)
            log = lab.log(R)
            assert f"shutdown reason={sig.name}" in log and "remaining_tasks=0\n" in log, log
            assert log.count("stopped ") == 4 and "runtime_shutdown=complete" in log
            assert not lab.pid(R) and not lab.file(R, "sock").exists()
            assert not lab.ip(R, "route show proto 242")
            emit(case=case, trial=i, variant=mode, log=log, **before)


if __name__ == "__main__":
    run(sys.argv[1], int(sys.argv[2]))
