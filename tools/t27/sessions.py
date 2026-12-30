"""Exercise real UDS sessions against Release router inside private M2 namespaces."""
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
from time import perf_counter_ns as now
from perf_lab import sandbox, seed, R, resources, emit, routes, ready
from perf_uds import connect, call, frame, receive
from runtime_lab import configure


def exercise(path, count, trial, lab):
    gate = Barrier(count)
    def worker(i):
        with connect(path) as s:
            def edit(name, mtu):
                call(s,"configure terminal")
                call(s,"interface "+name)
                call(s,f"mtu {mtu}")
                call(s,"exit")
            edit("lan", 1300+i)
            gate.wait(timeout=10)
            s.sendall(frame("commit"))
            result = receive(s)
            if not result["ok"]:
                assert "Conflict" in result["error"], result
                assert f"mtu {1300+i}" in call(s,"show candidate-config")[0]["output"]
            call(s,"abort")
            gate.wait(timeout=10)
            samples=[]
            for j in range(20):
                t = now()
                edit(f"test{i}",1400+(j%2))
                call(s,routes(200+i,201+i,j%2==1).strip())
                call(s,"commit")
                call(s,"abort")
                call(s,"show system status")
                samples.append(now()-t)
            edit(f"test{i}", 1200)
            return result["ok"],samples
    call_path = lambda cmd: lab.cli(R,cmd)
    call_path("configure terminal\ninterface lan\nmtu 1500\ncommit")
    before = resources(lab)
    t=now()
    with ThreadPoolExecutor(count) as pool:
        runs=list(pool.map(worker,range(count)))
    elapsed=now()-t
    assert sum(ok for ok,_ in runs)==1
    after=resources(lab)
    values=sorted(v for _,samples in runs for v in samples)
    assert "mtu 1200" not in call_path("show running-config")
    emit(case="sessions",n=count,trial=trial,elapsed=elapsed,
         throughput=len(values)*1e9/elapsed, cpu=after["cpu_s"]-before["cpu_s"],
         samples=values, **after)


configure("2")
with sandbox() as lab:
    seed(lab,100)
    lab.start(R)
    ready(lab,100)
    path=lab.file(R,"sock")
    for count in (1,4,8,16):
        for trial in range(4):
            exercise(path,count,trial,lab)
    with connect(path) as s:
        def action(cmd):
            with connect(path) as client:
                return call(client,cmd)
        with ThreadPoolExecutor(2) as pool:
            for i in range(20):
                call(s,"configure terminal")
                call(s,"interface independent")
                call(s,f"mtu {1430+i}")
                f=pool.submit(action,"save" if i%2==0 else "rollback")
                call(s,"commit")
                f.result()
                call(s,"abort")
    print("PASS concurrent save rollback disconnect")
    lab.stop(R)
