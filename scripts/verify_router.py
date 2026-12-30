"""Acceptance checks run the release product in disposable, isolated namespaces."""
from concurrent.futures import ThreadPoolExecutor
import ipaddress
import json
import os
from pathlib import Path
import signal
import subprocess as sp
import sys
import tempfile
import time

from nos_lab import Lab, NODES, ROUTER, wait
from nos_env import HOSTS

DEST = "192.168.3.0/24"
ROUTE = "ip route "+DEST+" 10.0.12.2"
EDIT = "configure terminal\n"
COUNTS = {"r1":3, "r2":4, "r3":3}


def configuration(node):
    ports,routes={
        "r1":([("lan","192.168.1.1/24"),("link12","10.0.12.1/30")],[(3,"10.0.12.2")]),
        "r2":([("link21","10.0.12.2/30"),("link23","10.0.23.1/30")],[(1,"10.0.12.1"),(3,"10.0.23.2")]),
        "r3":([("link32","10.0.23.2/30"),("lan","192.168.3.1/24")],[(1,"10.0.23.1")]),
    }[node]
    lines=["configure terminal"]
    for name,addr in ports:
        lines.extend([f"interface {name}","no shutdown","mtu 1500","ip address "+addr,"exit"])
    lines.extend(f"ip route 192.168.{n}.0/24 {g}" for n,g in routes)
    return "\n".join(lines)


def ping(lab,up=True):
    for a,b in ("ab","ba"):
        result=sp.run(lab.execute(a,"ping","-c1","-W","0.5",HOSTS[b]),stdout=sp.DEVNULL)
        assert result.returncode==(0 if up else 1),(a,b,result)
    print("ping both",up)


def tcp(lab, src, dst):
    pre = "import socket;s=socket.socket();s.settimeout(5);data=bytes(range(256))*256;"
    server = pre + "s.bind(('',0));s.listen();print(s.getsockname()[1],flush=True);c,_=s.accept();c.settimeout(5);assert c.makefile('rb').read()==data;c.sendall(b'ok')"
    with sp.Popen(lab.execute(dst, "python3", "-c", server), stdout=sp.PIPE, text=True) as p:
        port = int(p.stdout.readline())
        client = pre + f"s.connect(('{HOSTS[dst]}',{port}));s.sendall(data);s.shutdown(1);assert s.makefile('rb').read()==b'ok'"
        sp.check_call(lab.execute(src, "python3", "-c", client))
        assert p.wait(timeout=6) == 0
    print("TCP verified 65536 bytes", src, dst)


def traffic(lab):
    ping(lab)
    tcp(lab,"a","b")
    tcp(lab,"b","a")


def sample(lab,node):
    pid=lab.pid(node)
    proc=Path(f"/proc/{pid}")
    fields=(proc/"stat").read_text().split()
    rss=int((proc/"status").read_text().split("VmRSS:")[1].split()[0])
    print(node,"rss_kib",rss,"fd",len(list((proc/"fd").iterdir())),
          "threads",len(list((proc/"task").iterdir())),"cpu_ticks",int(fields[13])+int(fields[14]))


def check(lab,node,verbose=False):
    n=COUNTS[node]
    wait(lambda: lab.cli(node,"show ip fib").count("table=254")==n)
    status=lab.cli(node,"show system status")
    rib=lab.cli(node,"show ip route")
    fib=lab.cli(node,"show ip fib")
    rows=json.loads(lab.ip(node,"-j -4 route show table main"))
    assert len(rows)==n and rib.count("ifindex=")==n, (status,rib,fib,rows)
    for row in rows:
        source="Static" if "gateway" in row else "Connected"
        base=f"{row['dst']} {source} via {row.get('gateway','-')} dev {row['dev']} ifindex="
        assert base in rib and base in fib, (base,rib,fib)
        if source=="Static":
            assert str(row["protocol"])=="242" and row["metric"]==4242
    assert status.count("sync=Ready")==3,status
    if verbose:
        print(node,status,lab.cli(node,"show interface"),rib,fib,rows,sep="\n")
    print("consistent",node,n)


def initial(lab):
    for node in NODES:
        lab.start(node)
    for node in NODES:
        print(node,lab.cli(node,"show running-config"),lab.cli(node,"show system status"))
        assert not lab.ip(node,"-4 addr") and not lab.ip(node,"route")
        assert not lab.file(node,"bin").exists()
    for node in NODES:
        edits=configuration(node)
        print(node,"CLI",edits,sep="\n")
        print(lab.cli(node,edits+"\nshow configuration diff\nabort"))
        assert not lab.ip(node,"-4 addr") and not lab.ip(node,"route")
        print(lab.cli(node,edits+"\ncommit"))
        assert not lab.file(node,"bin").exists()
    for node in NODES:
        check(lab,node,True)
        print(node,lab.cli(node,"save"))
    traffic(lab)


def stop_all(lab):
    for node in NODES:
        lab.stop(node)
        assert "proto 242" not in lab.ip(node,"route")


def stress(lab):
    initial(lab)
    for i in range(50):
        lab.stop("r1",signal.SIGINT if i%2 else signal.SIGTERM)
        assert "proto 242" not in lab.ip("r1","route")
        lab.start("r1")
        check(lab,"r1")
        if i%10==0:
            ping(lab)
        print("restart",i+1,"PASS")
    start=time.monotonic()
    i=0
    with ThreadPoolExecutor(4) as pool:
        while time.monotonic()-start<300:
            replies=list(pool.map(lambda item: lab.cli(*item),[
                ("r1","show ip route"),("r2","show ip fib"),("r3","show interface"),
                ("r1","show system status")]))
            assert "Static" in replies[0] and replies[1].count("table=254")==4
            lab.cli("r1",EDIT+"no "+ROUTE+"\ncommit")
            wait(lambda: "not found" in lab.cli("r1","show ip fib "+DEST))
            assert "proto 242" not in lab.ip("r1","route")
            lab.cli("r1",EDIT+ROUTE+"\ncommit\nsave")
            wait(lambda: "protocol=242" in lab.cli("r1","show ip fib "+DEST))
            if i%5==0:
                ping(lab)
                for node in NODES:
                    sample(lab,node)
            i+=1
            print("cycle",i,"PASS")
            time.sleep(.25)
    print("elapsed",time.monotonic()-start,"cycles",i)
    for node in NODES:
        check(lab,node)
    traffic(lab)
    stop_all(lab)


def main():
    mode=sys.argv[1]
    with tempfile.TemporaryDirectory() as temp:
        lab=Lab(Path(temp)/"lab",True)
        lab.setup()
        try:
            {"functional":functional,"stress":stress,"scale":scale}[mode](lab)
        finally:
            for node,p in list(lab.children.items()):
                if p.poll() is None:
                    p.terminate()
                    try:
                        p.wait(timeout=30)
                    except sp.TimeoutExpired:
                        p.kill()
                        p.wait()
            for node in NODES:
                log=lab.file(node,"log")
                if log.exists():
                    print(node,"product log",log.read_text(),sep="\n")
            lab.destroy()
    assert not Path(temp).exists()
    print("PASS Router",mode)


def reject(args,reason):
    result=sp.run(args,text=True,capture_output=True,timeout=10)
    print("rejected",result.returncode,result.stderr.strip())
    assert result.returncode>0 and reason in result.stderr,reason
    return result.stderr


def faults(lab,saved):
    import struct
    import zlib

    def envelope(payload,fmt=2):
        body=struct.pack("<IQ",fmt,1)+payload
        return body+struct.pack("<I",zlib.crc32(body))

    sock=lab.file("r1","sock")
    bad=lab.file("r1","bad")
    args=lab.args("r1")
    args[-2]=str(bad)
    rows=[json.loads(row) for row in saved[12:-4].splitlines()]
    next(row for row in rows if row[0]=="lan")[1]["mtu"]=1
    for data,reason in [(b"broken","Corrupt"),(saved[:-1]+bytes([saved[-1]^1]),"Corrupt"),
                        (envelope(b"{}",1),"UnsupportedFormat"),(envelope(b"{\n"),"Json"),
                        (envelope(b"".join(json.dumps(row).encode()+b"\n" for row in rows)),"Invalid")]:
        bad.write_bytes(data)
        reject(args,reason)
        assert bad.read_bytes()==data and not sock.exists()
    bad.chmod(0)
    reject(args[:4]+["setpriv","--bounding-set=-dac_override,-dac_read_search"]+args[4:],"PermissionDenied")
    bad.unlink()
    bad.mkdir()
    reject(args,"regular file")
    args=lab.args("r1")
    sock.write_bytes(b"reserved")
    reject(args,"Management")
    assert sock.read_bytes()==b"reserved"
    sock.unlink()
    reject(args[:4]+["setpriv","--bounding-set=-net_admin"]+args[4:],"CAP_NET_ADMIN")
    assert not sock.exists()
    error=reject(args[:4]+["prlimit","--nofile=11:11","--"]+args[4:],"failed")
    assert "remaining_tasks=0" in error and not sock.exists()
    assert lab.file("r1","bin").read_bytes()==saved


def functional(lab):
    for flag in ["--help","--version"]:
        print(sp.check_output([ROUTER,flag],text=True))
    for flags in [["--bad"],["--socket"],["--startup","a","--startup","b"]]:
        reject([ROUTER,*flags],"nos-router:")
    initial(lab)
    reject(lab.args("r1"),"Management")
    with sp.Popen(lab.command("r1"),stdin=sp.PIPE,stdout=sp.PIPE,stderr=sp.PIPE,text=True) as p:
        p.stdin.write(EDIT+"interface lan\nmtu 1480\nexit\nno "+ROUTE+"\n")
        p.stdin.flush()
        assert "Candidate" in p.stdout.readline() and "interface lan" in p.stdout.readline() and "updated" in p.stdout.readline()
        assert ROUTE in lab.cli("r1","show running-config")
        check(lab,"r1")
        print(lab.cli("r1",EDIT+"interface lan\nmtu 1490\ncommit"))
        _,err=p.communicate("commit\n",timeout=5)
        assert p.returncode==1 and "Conflict" in err
        print(err.strip())
    print(lab.cli("r1","rollback"))
    assert lab.cli("r1","exit")=="bye"
    ping(lab)
    startup=lab.file("r1","bin")
    saved=startup.read_bytes()

    def change(cmd,up):
        print(cmd,lab.cli("r1",EDIT+cmd+"\ncommit"))
        if up:
            for node in NODES:
                check(lab,node)
        else:
            wait(lambda:"not found" in lab.cli("r1","show ip fib "+DEST))
            assert not lab.ip("r1","route show "+DEST)
        ping(lab,up)

    change("interface link12\nshutdown",False)
    assert "admin=Down" in lab.cli("r1","show interface link12")
    change("interface link12\nno shutdown",True)
    change("no "+ROUTE,False)
    change(ROUTE,True)
    assert startup.read_bytes()==saved
    print(lab.cli("r1",EDIT+"no "+ROUTE+"\nsave\nabort"))
    saved=startup.read_bytes()
    configs={n:lab.cli(n,"show startup-config").replace("Startup","Running",1) for n in NODES}
    for node in NODES:
        assert configs[node]==lab.cli(node,"show running-config")
    change("no "+ROUTE,False)
    assert startup.read_bytes()==saved
    for node in NODES:
        lab.stop(node,signal.SIGINT if node=="r1" else signal.SIGTERM)
        assert "proto 242" not in lab.ip(node,"route")
        print("retained",node,lab.ip(node,"-4 addr"))
    faults(lab,saved)
    print("cold start without replay")
    for node in NODES:
        lab.start(node)
        assert configs[node]==lab.cli(node,"show running-config")
    for node in NODES:
        check(lab,node,True)
    traffic(lab)
    print(lab.cli("r1",EDIT+"interface lan\nno ip address 192.168.1.1/24\ncommit"))
    version=lab.cli("r1","show running-config").splitlines()[0].split("=")[1]
    wait(lambda:f"Interface sync=Ready config=Some({version})" in lab.cli("r1","show system status"))
    assert "192.168.1.1/24" in lab.ip("r1","-4 addr show lan")
    print("historical address retained",lab.cli("r1","show interface lan"))
    print(lab.cli("r1","rollback"))
    check(lab,"r1")
    lab.stop("r1",signal.SIGKILL)
    old=lab.ip("r1","route show "+DEST)
    sock=lab.file("r1","sock")
    assert "proto 242" in old and sock.is_socket() and startup.read_bytes()==saved
    assert "192.168.1.1/24" in lab.ip("r1","-4 addr show lan")
    print("SIGKILL retained",old)
    reject(lab.args("r1"),"stale socket")
    # Quarantine only our known dead fixture endpoint in this disposable lab.
    sock.rename(lab.file("r1","stale"))
    lab.start("r1")
    wait(lambda:"Conflict" in lab.cli("r1","show ip forwarding failures"))
    print(lab.cli("r1","show ip forwarding failures"))
    assert "not found" in lab.cli("r1","show ip fib "+DEST)
    for node in NODES:
        lab.stop(node)
    assert lab.ip("r1","route show "+DEST)==old and startup.read_bytes()==saved


# Independent test observer in R1. RTMGRP_IPV4_ROUTE, RTM_NEWROUTE, protocol 242.
MONITOR = """
import socket,struct,sys,time
s=socket.socket(socket.AF_NETLINK,socket.SOCK_RAW,0)
s.setsockopt(socket.SOL_SOCKET,socket.SO_RCVBUF,4194304)
s.bind((0,0x40))
s.settimeout(30)
print('ready',flush=True)
seen=[]
while len(seen)<int(sys.argv[1]):
    data=s.recv(65536)
    stamp=time.monotonic_ns()
    while data:
        length,kind=struct.unpack_from('=IH',data)
        assert length>=16
        if kind==24 and data[21]==242:
            seen.append(stamp)
        data=data[(length+3)&~3:]
print(len(seen),seen[0],seen[-1])
"""


def restore(lab,n):
    with sp.Popen(lab.execute("r1","python3","-c",MONITOR,str(n)),stdout=sp.PIPE,text=True) as proc:
        try:
            assert proc.stdout.readline().strip()=="ready"
            stamp=time.monotonic_ns()
            lab.start("r1")
            wait(lambda:f"confirmed_rows={n+2} " in lab.log("r1"),90)
            print("restored",n,"wall_ms",round((time.monotonic_ns()-stamp)/1e6,3))
            count,first,last=map(int,proc.stdout.readline().split())
            assert count==n and proc.wait(timeout=5)==0
            print("kernel events",n,"first_us",(first-stamp)//1000,"last_us",(last-stamp)//1000,
                  "span_us",(last-first)//1000)
        finally:
            if proc.poll() is None:
                proc.kill()


def scale(lab):
    print("clock_ticks",os.sysconf("SC_CLK_TCK"))
    lab.start("r1")
    wait(lambda:"fib_us=" in lab.log("r1"))
    print("idle start")
    sample(lab,"r1")
    time.sleep(2)
    sample(lab,"r1")
    print("idle end")
    lab.stop("r1")
    initial(lab)
    previous=0
    for n in [100,1000,10000]:
        lines=["configure terminal"]
        if not previous:
            lines.append("no "+ROUTE)
        for i in range(previous,n):
            lines.append(f"ip route {ipaddress.IPv4Address(0xc6120000+i)}/32 10.0.12.2")
        lines.extend(["commit","save"])
        result=lab.cli("r1","\n".join(lines))
        print("configured",n,result.splitlines()[-2:])
        wait(lambda:lab.cli("r1","show ip fib").count("protocol=242")==n,90)
        lab.stop("r1")
        assert "proto 242" not in lab.ip("r1","route")
        restore(lab,n)
        print(lab.log("r1"))
        rib=lab.cli("r1","show ip route")
        fib=lab.cli("r1","show ip fib")
        rows=json.loads(lab.ip("r1","-j route show table main"))
        expected={str(ipaddress.IPv4Address(0xc6120000+i)) for i in range(n)}
        actual={row["dst"].split("/")[0] for row in rows if row.get("gateway")=="10.0.12.2"
                and str(row["protocol"])=="242" and row["dev"]=="link12" and row["metric"]==4242}
        for out in (rib,fib):
            assert {line.split("/")[0] for line in out.splitlines() if " Static via 10.0.12.2 dev link12 " in line}==expected
        assert actual==expected and len(rows)==n+2
        print("verified",n,"RIB FIB kernel")
        sample(lab,"r1")
        previous=n
    stop_all(lab)


if __name__=="__main__":
    main()
