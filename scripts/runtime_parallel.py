"""Prove actual concurrent execution inside the real CLI FIB query."""
import subprocess as sp
import tempfile
import signal
import os
from runtime_lab import R, sandbox, configure, emit, seed, ready, workers, measure


def intersect(events, tids):
    runs = []
    active = {}
    for ns, tid, cpu, start in sorted(events):
        assert str(tid) in tids
        if start:
            assert tid not in active
            active[tid] = ns, cpu
        else:
            begin, core = active.pop(tid)
            assert cpu == core
            runs.append((begin, ns, cpu, tid))
    assert not active
    best = 0
    witness = None
    runs.sort()
    for i, a in enumerate(runs):
        for j in range(i+1, len(runs)):
            b = runs[j]
            if b[0] >= a[1]:
                break
            if b[2] == a[2] or b[3] == a[3]:
                continue
            overlap = min(a[1], b[1])-max(a[0], b[0])
            if overlap > best:
                best = overlap
                witness = [a, b]
    emit(case="parallel", runs=len(runs), overlap_ns=best, witness=witness)
    assert best > 100_000, "no sustained cross-CPU overlap"


def run():
    configure("2")
    with sandbox() as lab, tempfile.TemporaryFile(mode="w+") as output:
        seed(lab, 10000)
        lab.start(R)
        ready(lab, 10000)
        pid = lab.pid(R)
        tids = workers(lab)
        assert len(tids) == 2
        binary = os.readlink(f"/proc/{pid}/exe")
        symbol, = [line.split()[-1] for line in sp.check_output(["nm", binary], text=True).splitlines()
                   if "nos_management3cli10forwarding4show" in line]
        # Split function intervals at every deschedule and resume, including migration.
        script = f'''
BEGIN {{ printf("armed\\n"); }}
uprobe:{binary}:{symbol} /pid == {pid}/ {{
    @inside[tid] = 1;
    printf("%llu %d %d 1\\n", nsecs, tid, cpu);
}}
uretprobe:{binary}:{symbol} /pid == {pid}/ {{
    printf("%llu %d %d 0\\n", nsecs, tid, cpu);
    delete(@inside[tid]);
}}
tracepoint:sched:sched_switch {{
    if (@inside[args.prev_pid]) {{
        printf("%llu %d %d 0\\n", nsecs, args.prev_pid, cpu);
    }}
    if (@inside[args.next_pid]) {{
        printf("%llu %d %d 1\\n", nsecs, args.next_pid, cpu);
    }}
}}'''
        emit(case="trace", script=script, tids=tids)
        with sp.Popen(["bpftrace", "-q", "-B", "none", "-e", script], stdout=output) as p:
            try:
                from runtime_lab import wait
                wait(lambda: p.poll() is not None or b"armed\n" in os.pread(output.fileno(), 8192, 0))
                assert p.poll() is None
                measure(lab, dict(variant="2", n=10000), 8, 12)
            finally:
                p.send_signal(signal.SIGINT)
                assert p.wait(timeout=15) == 0
        output.seek(0)
        for line in output:
            if line.strip() == "armed":
                break
            print("trace preamble", line.rstrip())
        else:
            raise RuntimeError("missing trace readiness")
        events = [list(map(int, row.split())) for row in output if row.strip()]
        emit(case="events", rows=events)
        intersect(events, tids)
        lab.stop(R)
        emit(case="stop", log=lab.log(R))
        assert not lab.ip(R, "route show proto 242")


if __name__ == "__main__":
    run()
