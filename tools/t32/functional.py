"""Persistent same-session command inventory, failures, and real terminal TAB."""
import os
import pty
import subprocess as sp
import termios
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
from perf_uds import frame, receive
import lab as m

R=m.R
m.configure("2")
with m.sandbox() as lab:
    m.initial(lab)
    path=lab.file(R,"sock")

    def run(s, command, expect="", ok=True):
        s.sendall(frame(command))
        reply=receive(s)
        result=reply["output"] if reply["ok"] else reply["error"]
        assert reply["ok"]==ok and expect in result,(command,reply)
        print(repr(command),ok,repr(result[:400]))
        return result

    with m.connect(path) as s:
        h=run(s,"help","show ip route")
        assert "mtu " not in h and run(s,"?")==h
        assert run(s,"sho\t")=="show"
        assert run(s,"show ip forwarding ?")=="differences\nfailures\nstatus"
        assert run(s,"show ip route ?")=="<PREFIX>\n<cr>\ncandidates\nstatus"
        for command in ["show version","show system status","show running-config",
                        "show startup-config","show configuration history","show interface",
                        "show interface lan","show interface status","show ip interface brief",
                        "show ip route","show ip route status","show ip route candidates",
                        "show ip route 192.168.3.1/24","show ip fib","show ip fib 192.168.3.1/24",
                        "show ip forwarding status","show ip forwarding failures",
                        "show ip forwarding differences"]:
            run(s,command)
        for bad,why in [("show ip forwarding f","expected"),("show ip route 10.0.0.1/40","32"),
                        ("show ip","expected"),("sh","unknown"),("mtu 1500","configure")]:
            run(s,bad,why,False)
        run(s,"configure terminal")
        assert "mtu " not in run(s,"help")
        run(s,"interface bad/name","invalid interface",False)
        run(s,"interface","NAME",False)
        run(s,"interface lan")
        assert run(s,"mt\t")=="mtu"
        assert "68..65535" in run(s,"mtu ?")
        for bad,why in [("mtu 67","68"),("mtu 65536","65535"),("ip address xxx/24","IPv4"),
                        ("ip route 1.0.0.0/8","GATEWAY"),("ip route 1.0.0.0/8 bad","gateway")]:
            run(s,bad,why,False)
        for cmd in ["mtu 1490","shutdown","no shutdown","ip address 192.0.2.1/24",
                    "no ip address 192.0.2.1/24","show candidate-config","show configuration diff",
                    "exit","no interface lan","no ip route 192.168.3.0/24 10.0.12.2",
                    "ip route 192.168.3.0/24 10.0.12.2","abort"]:
            run(s,cmd)
        assert "mtu 1500" in run(s,"show running-config")
        for cmd in ["configure terminal","interface lan","mtu 1490","commit","exit","rollback",
                    "configure terminal","interface lan","mtu 1480","commit","exit","rollback 4",
                    "rollback to 4","save","exit"]:
            run(s,cmd)
    gate=Barrier(4)
    def worker(i):
        with m.connect(path) as s:
            gate.wait(10)
            for _ in range(16):
                if i==0:
                    run(s,"unknown","unknown",False)
                    run(s,"show interface none32","not found",False)
                else:
                    run(s,["","show ip route","show ip fib","show interface lan"][i],
                        ["","Static","protocol=242","ifindex="][i])
            if i==0:
                run(s,"configure terminal")
                run(s,"no interface lan")
                s.sendall(frame("commit")[:3])
            else:
                run(s,"exit","bye")
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(worker,range(4)))
    assert "interface lan" in lab.cli(R,"show running-config")
    print("PASS four isolated sessions including error and partial disconnect")
    master,slave=pty.openpty()
    before=termios.tcgetattr(slave)
    try:
        with sp.Popen(lab.command(R),stdin=slave,stdout=sp.PIPE,stderr=sp.PIPE) as cli:
            assert cli.stdout.read(5)==b"nos> "
            os.write(master,b"sho\tver\t\nconf\tter\t\nint\tlan\nmt\t1490\nabort\nexit\n")
            out,err=cli.communicate(timeout=10)
            print(out,err)
            assert not err and cli.returncode==0 and b"nos-router " in out and b"candidate updated" in out
            assert before==termios.tcgetattr(slave)
    finally:
        os.close(master)
        os.close(slave)
    print("PASS interactive TAB and terminal restoration")
    for node in m.NODES:
        m.finish(lab,node)
