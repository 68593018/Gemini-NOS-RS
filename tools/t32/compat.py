"""Run every migration row against both servers, including cross-version save/load."""
from pathlib import Path
import re
import lab as m

R=m.R
root=Path("target/t32").resolve()
rows=[line.split("|")[2] for line in Path("docs/reports/RS-T32-command-migration.md").read_text().splitlines()
      if re.match(r"^\|\d+\|",line)]
assert len(rows)==39 and len(set(rows))==39
m.configure("2")
with m.sandbox() as lab:
    outputs=[]
    for tag in "AB":
        m.nos_lab.ROUTER=root/tag/"nos-router"
        if tag=="A":
            m.initial(lab)
        else:
            lab.start(R)
            m.ready(lab,1)
        covered=set()
        with m.connect(lab.file(R,"sock")) as sock:
            def check(pattern,**params):
                cmd=pattern
                for name,value in params.items():
                    cmd=cmd.replace(name,str(value))
                assert pattern in rows,pattern
                result=m.call(sock,cmd)[0]["output"]
                print(tag,rows.index(pattern)+1,cmd,repr(result))
                covered.add(pattern)
                return result
            running=check("show running-config")
            outputs.append(running)
            assert running.replace("Running","Startup",1)==check("show startup-config")
            for cmd in rows:
                if cmd.startswith("show ") and cmd not in ("show candidate-config","show configuration diff"):
                    check(cmd,NAME="lan",PREFIX="192.168.3.0/24")
            assert check("help")==check("?")
            check("configure terminal")
            check("interface NAME",NAME="lan")
            check("mtu N",N=1490)
            check("shutdown")
            check("no shutdown")
            check("ip address IPv4/LEN",**{"IPv4/LEN":"192.0.2.1/24"})
            check("no ip address IPv4/LEN",**{"IPv4/LEN":"192.0.2.1/24"})
            check("exit")
            check("no interface NAME",NAME="lan")
            for prefix in ("no ",""):
                check(prefix+"ip route PREFIX GATEWAY",PREFIX="192.168.3.0/24",GATEWAY=m.GW)
            check("show candidate-config")
            check("show configuration diff")
            check("abort")
            check("save")
            for undo in ("rollback","rollback VERSION","rollback to VERSION"):
                data=check("configure terminal")
                version=int(re.search(r"base=(\d+)",data)[1])
                check("interface NAME",NAME="lan")
                check("mtu N",N=1490)
                check("commit")
                check("exit")
                check(undo,VERSION=version+int(undo=="rollback VERSION"))
            assert check("exit")=="bye"
        assert set(rows)==covered, set(rows)-covered
        print("PASS",tag,len(covered))
        m.finish(lab,R)
    assert outputs[0]==outputs[1]
    print("PASS unchanged Running from A Startup")
    for node in ("r2","r3"):
        m.finish(lab,node)
