"""Production acceptance with actual Unix sessions, cold boots and netns state."""
import re
from perf_lab import R, sandbox, seed, ready, routes, wait
from perf_uds import connect, call, frame, receive


def reject(s,cmd,reason):
    s.sendall(frame(cmd))
    r=receive(s)
    assert not r["ok"] and reason in r["error"],r


def cli(s,commands):
    for line in commands.splitlines():
        result=call(s,line)[0]["output"]
    return result


def version(s):
    return int(re.search(r"version=(\d+)", cli(s,"show running-config"))[1])


with sandbox() as lab:
    seed(lab,3)
    lab.start(R)
    ready(lab,3)
    path=lab.file(R,"sock")
    startup=lab.file(R,"bin")
    original=startup.read_bytes()
    key=routes(7,8).strip()
    with connect(path) as a,connect(path) as b:
        base=version(a)
        cli(a,"configure terminal\ninterface lan\nmtu 1470\nexit\n"+key)
        assert key not in cli(b,"show running-config")
        assert "+ "+key in cli(a,"show configuration diff")
        cli(b,"configure terminal\ninterface link12\nmtu 1480\ncommit")
        cli(a,"commit")
        assert version(a)==base+2
        ready(lab,4)
        wait(lambda:"mtu 1470 " in lab.ip(R,"link show lan"))
        assert "changes=2" in cli(b,"show configuration history")
        assert key in cli(b,"show candidate-config")
        print("PASS independent sessions cross-table history")
        cli(a,"interface lan\nmtu 1490\nexit\nno "+key)
        cli(b,"interface lan\nmtu 1480\ncommit")
        reject(a,"commit","Conflict")
        assert key in cli(b,"show running-config")
        assert key not in cli(a,"show candidate-config")
        cli(a,"interface lan\nmtu 1480\ncommit")
        ready(lab,3)
        assert key not in cli(b,"show running-config")
        cli(a,"interface lan\nmtu 1460\nexit\n"+key+"\ncommit")
        ready(lab,4)
        assert version(a)==base+5
        print("PASS conflict atomicity candidate retry delete")
        cli(b,"abort")
        cli(b,f"rollback to {base}")
        assert version(b)==base+6
        ready(lab,3)
        wait(lambda:all("mtu 1500 " in lab.ip(R,"link show "+k) for k in ("lan","link12")))
        assert key not in cli(a,"show running-config")
        assert startup.read_bytes()==original
        reject(a,"rollback to 18446744073709551615","HistoryUnavailable")
        print("PASS multi-version rollback convergence unsaved")
        cli(a,"interface cancel27\nmtu 1300\nabort")
        assert "cancel27" not in cli(b,"show running-config")
        cli(a,"configure terminal\ninterface pending27\nmtu 1400")
        cli(b,"configure terminal\ninterface lan\nmtu 1450\ncommit")
        cli(b,"abort")
        cli(b,"configure terminal\ninterface missing27\ncommit")
        wait(lambda:"Failed" in cli(b,"show interface status"))
        cli(b,"no interface missing27\ncommit")
        wait(lambda:"missing27" not in cli(b,"show interface status"))
        assert "missing27" not in cli(b,"show running-config")
        print("PASS abort failed-apply interface delete")
        startup.rename(lab.file(R,"original"))
        startup.mkdir()
        reject(b,"save","Io")
        assert "mtu 1450" in cli(b,"show running-config")
        startup.rmdir()
        lab.file(R,"original").rename(startup)
        assert startup.read_bytes()==original
        print("PASS save failure isolation")
    lab.stop(R)
    lab.start(R)
    ready(lab,3)
    with connect(path) as s:
        assert version(s)==base
        assert "mtu 1450" not in cli(s,"show running-config")
        assert "records=0 keys=0" in cli(s,"show configuration history")
        assert "pending27" not in cli(s,"show running-config")
        reject(s,"rollback","HistoryUnavailable")
    lab.stop(R)
    print("PASS cold boot unsaved discarded empty history")
