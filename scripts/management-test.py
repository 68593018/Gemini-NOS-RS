"""RS-T12 topology with blank routers and external nos-cli processes."""
import json
import os
from pathlib import Path
import socket
import struct
import subprocess as sp
import sys
import tempfile
import time
import uuid
from concurrent.futures import ThreadPoolExecutor

mode, binary, client = sys.argv[1:]
assert mode in ("functional", "stress", "scale")
tag = "t13-" + uuid.uuid4().hex
ns = {n: tag+n for n in ("a", "r1", "r2", "r3", "b")}
procs = {}
clock = time.monotonic


def ip(node, args):
    return sp.check_output(["ip", "-n", ns[node], *args.split()], text=True).strip()


def execute(node, *args):
    return ["ip", "netns", "exec", ns[node], *args]


hosts = {"a": "192.168.1.10", "b": "192.168.3.10"}


def ping(ok=True):
    for src, dst in ("ab", "ba"):
        result = sp.run(execute(src, "ping", "-c1", "-W", "0.3", hosts[dst]), stdout=sp.DEVNULL)
        assert result.returncode == (0 if ok else 1), (src, ok)
        print("ping", src, dst, "reachable", ok)


def tcp(src, dst):
    pre = "import socket;s=socket.socket();s.settimeout(5);data=bytes(range(256))*256;"
    server = pre + "s.bind(('',0));s.listen();print(s.getsockname()[1],flush=True);c,_=s.accept();c.settimeout(5);assert c.makefile('rb').read()==data;c.sendall(b'ok')"
    with sp.Popen(execute(dst, "python3", "-c", server), stdout=sp.PIPE, text=True) as p:
        port = int(p.stdout.readline())
        client = pre + f"s.connect(('{hosts[dst]}',{port}));s.sendall(data);s.shutdown(1);assert s.makefile('rb').read()==b'ok'"
        sp.check_call(execute(src, "python3", "-c", client))
        assert p.wait(timeout=6) == 0
    print("TCP verified 65536 bytes", src, dst)


def topology():
    for name in ns.values():
        sp.check_call(["ip", "netns", "add", name])
    for x, a, y, b in [("a","eth0","r1","lan"), ("r1","link12","r2","link21"),
                       ("r2","link23","r3","link32"), ("r3","lan","b","eth0")]:
        ip(x, f"link add {a} type veth peer name {b} netns {ns[y]}")
    for node, addr in hosts.items():
        ip(node, "link set eth0 up")
        ip(node, f"addr add {addr}/24 dev eth0")
        ip(node, f"route add default via {addr[:-1]}")
    for node in ("r1", "r2", "r3"):
        target = sp.check_output(execute(node, "readlink", "/proc/self/ns/net"), text=True).strip()
        assert target != os.readlink("/proc/self/ns/net")
        procs[node] = sp.Popen(execute(node, "env", "TEST_NETNS="+target, binary, node))
    timing={}
    for node in procs:
        wait(lambda: Path(node+".sock").is_socket())
        assert Path(node+".sock").stat().st_mode & 0o777 == 0o600
        assert not ip(node,"-4 addr") and not ip(node,"route")
        print(node,"empty",cli(node,"show running-config"))
        assert "version=0" in cli(node,"show running-config")
        edits=configuration(node)
        print(node,cli(node,edits+"\nshow candidate-config\nshow configuration diff\nabort"))
        assert not ip(node,"-4 addr") and not ip(node,"route")
        start=clock()
        print(node,cli(node,edits+"\ncommit"))
        committed=clock()
        timing[node]=(start,committed)
    for node, count in [("r1",3),("r2",4),("r3",3)]:
        wait(lambda: cli(node,"show ip fib").count("table=254")==count)
        start,committed=timing[node]
        print(node,"mixed_commit_ms",round((committed-start)*1000,3),"confirmed_ms",round((clock()-start)*1000,3))
        for cmd in ["show running-config","show interface","show ip interface brief",
                    "show interface status","show ip route","show ip route candidates",
                    "show ip route status","show ip fib","show ip forwarding status",
                    "show ip forwarding differences","show system status"]:
            print(node,cmd,cli(node,cmd))
        assert cli(node,"show ip forwarding status").count("Installed")==count
        assert ip(node,"route").count("proto 242")==count-2
        print(node,ip(node,"-4 addr"),ip(node,"route"))
    ping()
    tcp("a","b")
    tcp("b","a")


def wait(check, seconds=15):
    end=clock()+seconds
    while not check():
        assert clock()<end, "condition timeout"
        time.sleep(.015)


def command(node):
    return [client,"--socket",str(Path(node+".sock").absolute())]


def cli(node,lines,ok=True):
    batch="\n" in lines
    r=sp.run(command(node)+([] if batch else ["-c",lines]),text=True,
             capture_output=True,input=lines if batch else None,timeout=60)
    assert (r.returncode==0)==ok,(node,lines[:120],r.returncode,r.stdout[-300:],r.stderr)
    return r.stdout.strip() if ok else r.stderr.strip()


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


def connect():
    s=socket.socket(socket.AF_UNIX)
    s.settimeout(12)
    s.connect("r1.sock")
    return s


def frame(line,i=1):
    data=json.dumps(dict(id=i,command=line)).encode()
    return struct.pack("!I",len(data))+data


def receive(s):
    def read(n):
        data=bytearray()
        while len(data)<n:
            b=s.recv(n-len(data))
            assert b,"unexpected EOF"
            data.extend(b)
        return data
    size,=struct.unpack("!I",read(4))
    return json.loads(read(size))


def call(s,line,i=1):
    start=time.perf_counter_ns()
    s.sendall(frame(line,i))
    r=receive(s)
    assert r["id"]==i and r["ok"],r
    return r,time.perf_counter_ns()-start


dest="192.168.3.0/24"
route="ip route "+dest+" 10.0.12.2"
edit="configure terminal\n"


def installed():
    return "protocol=242" in cli("r1","show ip fib "+dest)


def pause():
    flag=Path("r1.pause")
    flag.touch()
    wait(lambda: not Path("r1.sock").exists())
    assert "proto 242" in ip("r1","route")
    ping()
    flag.unlink()
    wait(lambda: Path("r1.sock").is_socket())
    wait(installed)


def abrupt():
    p=sp.Popen(command("r1"),stdin=sp.PIPE,stdout=sp.PIPE,text=True)
    try:
        p.stdin.write(edit+"no "+route+"\n")
        p.stdin.flush()
        assert "Candidate" in p.stdout.readline()
        assert "updated" in p.stdout.readline()
    finally:
        p.kill()
        p.wait()
    assert route in cli("r1","show running-config")
    assert installed()


def mixed(i):
    with connect() as slow, connect() as bad:
        slow.sendall(b"\0")
        bad.sendall(struct.pack("!I",1)+b"{")
        assert not receive(bad)["ok"]
        with ThreadPoolExecutor(4) as pool:
            result=list(pool.map(lambda cmd:cli("r1",cmd),
                                 ["show interface","show ip route","show ip fib","show system status"]))
        assert "Static" in result[1] and "protocol=242" in result[2]
    cli("r1",edit+"no "+route+"\nabort\nsave")
    cli("r1",edit+"no "+route+"\ncommit")
    wait(lambda:not installed())
    assert "proto 242" not in ip("r1","route")
    cli("r1","rollback")
    wait(installed)
    abrupt()
    if i%10==0:
        pause()
    ping()
    Path("r1.sample").touch()
    wait(lambda:not Path("r1.sample").exists())
    print("cycle",i,"PASS")
    time.sleep(.18)


def main():
    topology()
    start=clock()
    if mode=="stress":
        i=0
        while clock()-start<300:
            mixed(i)
            i+=1
    elif mode=="functional":
        mixed(0)
        functional()
    else:
        scale()
    print(mode,"elapsed",clock()-start)
    for node,p in procs.items():
        Path(node+".stop").touch()
        assert p.wait(timeout=20)==0
        assert not Path(node+".sock").exists()
        assert all("proto kernel" in row for row in ip(node,"route").splitlines())
        print(node,"socket removed, kernel routes only")


def protocol():
    with connect() as s:
        packet=frame("show version",2)
        s.sendall(packet[:2])
        time.sleep(.02)
        s.sendall(packet[2:]+frame("?",3))
        assert receive(s)["id"]==2 and receive(s)["id"]==3
    for data in [struct.pack("!I",8193),bytes(4),struct.pack("!I",1)+b"!",struct.pack("!I",2)+b"{}"]:
        with connect() as s:
            s.sendall(data)
            r=receive(s)
            assert not r["ok"] and r["close"]
            print("invalid frame",r["error"])
    with connect() as s:
        s.sendall(b"\0")
        assert installed()
        assert "timeout" in receive(s)["error"]
    time.sleep(.1)
    clients=[connect() for _ in range(16)]
    try:
        for s in clients:
            call(s,"show version")
        sample()
        assert "nos-cli" in cli("r1","show version",False)
    finally:
        for s in clients:
            s.close()
    time.sleep(.1)
    assert installed()
    print("PASS framing timeout and 16 session cap")


def conflicts():
    # Two real clients hold independent editing contexts.
    with sp.Popen(command("r1"),stdin=sp.PIPE,stdout=sp.PIPE,stderr=sp.PIPE,text=True) as a:
        a.stdin.write(edit+"no "+route+"\n")
        a.stdin.flush()
        assert "Candidate" in a.stdout.readline() and "updated" in a.stdout.readline()
        assert route in cli("r1","show running-config") and installed()
        print("winner",cli("r1",edit+"interface lan\nmtu 1490\ncommit"))
        out,err=a.communicate("commit\n",timeout=5)
        assert a.returncode==1 and "Conflict" in err
        print("loser",err.strip())
    wait(lambda:"mtu=1490" in cli("r1","show interface lan"))
    assert "Conflict" in cli("r1","rollback 0",False)
    print(cli("r1","rollback"))
    wait(lambda:"mtu=1500" in cli("r1","show interface lan"))


def persistence():
    path=Path("r1.startup")
    path.unlink(missing_ok=True)
    print("absent",cli("r1","show startup-config",False))
    path.mkdir()
    print("save failed",cli("r1","save",False))
    path.rmdir()
    print(cli("r1",edit+"no "+route+"\nsave\nabort"))
    startup=cli("r1","show startup-config")
    assert route in startup and startup.replace("Startup","Running")==cli("r1","show running-config")
    print(startup)
    path.write_bytes(b"damaged")
    assert "Corrupt" in cli("r1","show startup-config",False)
    print("PASS Startup corrupt, running intact")
    assert installed()
    cli("r1","save")


def change(lines,check):
    start=clock()
    print(cli("r1",edit+lines+"\ncommit"))
    commit=clock()
    wait(check)
    print(lines,"client_commit_ms",round((commit-start)*1000,3),
          "confirmed_ms",round((clock()-start)*1000,3))


def client_errors():
    import pty
    master,slave=pty.openpty()
    try:
        with sp.Popen(command("r1"),stdin=slave,stdout=sp.PIPE,stderr=sp.PIPE,text=True) as p:
            os.write(master,b"invalid\nshow version\nexit\n")
            out,err=p.communicate(timeout=4)
            assert p.returncode==0 and "nos>" in out and "Gemini NOS" in out and "unknown" in err
    finally:
        os.close(master)
        os.close(slave)
    with socket.socket(socket.AF_UNIX) as listener:
        listener.bind("mock.sock")
        listener.listen()
        for fault in ("eof","mismatch","timeout"):
            with sp.Popen(command("mock")+["-c","show version"],stderr=sp.PIPE,text=True) as p:
                listener.settimeout(5)
                conn,_=listener.accept()
                with conn:
                    receive(conn)
                    if fault=="eof":
                        conn.shutdown(socket.SHUT_RDWR)
                    elif fault=="mismatch":
                        b=json.dumps(dict(id=40,ok=True,output="",error=None,close=False,query_ns=0,execute_ns=0)).encode()
                        conn.sendall(struct.pack("!I",len(b))+b)
                    _,err=p.communicate(timeout=15)
                    assert p.returncode==2 and err
                    print("client fault",fault,err.strip())
    Path("mock.sock").unlink()
    print("PASS interactive recovery and transport errors")


def functional():
    print("socket mode",oct(Path("r1.sock").stat().st_mode&0o777))
    print(cli("r1","help"))
    assert cli("r1","?")==cli("r1","help")
    assert cli("r1","exit")=="bye"
    print("invalid",cli("r1","bad command",False))
    assert "nos-cli" in cli("missing","show version",False)
    before=cli("r1","show running-config")
    for invalid in ["interface lan\nmtu 20\nexit\nno "+route,"ip route 10.0.0.0/8 127.0.0.1"]:
        print("validation",cli("r1",edit+invalid+"\ncommit",False))
        assert cli("r1","show running-config")==before
    protocol()
    client_errors()
    conflicts()
    persistence()
    saved=cli("r1","show startup-config")
    change("no "+route,lambda:not installed())
    assert cli("r1","show startup-config")==saved
    assert not ip("r1","route show "+dest)
    ping(False)
    print(cli("r1","rollback"))
    wait(installed)
    ping()
    change("interface link12\nshutdown",lambda:not installed())
    assert "admin=Down" in cli("r1","show interface link12")
    print(cli("r1","show ip route candidates"))
    assert "Unresolved" in cli("r1","show ip route candidates")
    ping(False)
    change("interface link12\nno shutdown",installed)
    wait(lambda:"protocol=242" in cli("r2","show ip fib 192.168.1.0/24"))
    ping()
    change("interface lan\nno ip address 192.168.1.1/24",lambda:not ip("r1","-4 addr show lan"))
    assert "192.168.1.1/24" not in cli("r1","show interface lan")
    cli("r1","rollback")
    wait(lambda:"192.168.1.1/24" in cli("r1","show interface lan"))
    ping()
    change("interface absent0\nno shutdown",lambda:"Failed" in cli("r1","show interface status"))
    print("application",cli("r1","show interface absent0"))
    cli("r1","rollback")
    # Foreign fault injection only after verified NOS installation.
    ip("r1","route replace "+dest+" via 192.168.1.10 proto 77 metric 4242")
    wait(lambda:"Conflict" in cli("r1","show ip forwarding failures"))
    for query in ["show ip route "+dest,"show ip fib "+dest,
                  "show ip forwarding failures","show ip forwarding differences"]:
        print(query,cli("r1",query))
    assert not installed() and "Static" in cli("r1","show ip route "+dest)
    assert "Conflict" in cli("r1","show ip forwarding differences")
    assert "proto 77" in ip("r1","route show "+dest)
    ip("r1","route del "+dest+" proto 77")
    wait(installed)
    with connect() as s:
        call(s,"configure terminal")
        call(s,"no "+route)
        pause()
        assert not s.recv(1)
    ping()
    print("PASS conflict rollback shutdown save abort disconnect restart")




def sample():
    flag = Path("r1.sample")
    flag.touch()
    wait(lambda: not flag.exists())


def bench(line, concurrency=1):
    import math
    import threading
    barrier = threading.Barrier(concurrency,action=sample)
    def worker(_):
        with connect() as s:
            call(s,"show version")
            barrier.wait(timeout=10)
            rows=[]
            for i in range(math.ceil(100/concurrency)):
                r,elapsed=call(s,line,i+1)
                q=r["query_ns"]
                work=r["execute_ns"]
                rows.append((elapsed,q,work-q,elapsed-work,len(r["output"].encode())))
            return rows
    print("begin",line,concurrency)
    with ThreadPoolExecutor(concurrency) as pool:
        data=[row for batch in pool.map(worker,range(concurrency)) for row in batch]
    def stats(values):
        values=sorted(values)
        return "/".join(str(round(values[math.ceil(p*len(values))-1]/1000,2)) for p in (.5,.95,.99))
    columns=list(zip(*data))
    print("bench",line,"sessions",concurrency,"samples",len(data),"output_bytes",max(columns[-1]),
          "us_e2e_query_format_residual",*(stats(c) for c in columns[:4]))
    sample()


def scale():
    import ipaddress
    for n in [100,1000,10000]:
        print("target",n)
        sample()
        with sp.Popen(command("r1"),stdin=sp.PIPE,stdout=sp.PIPE,text=True) as p:
            def send(line):
                p.stdin.write(line+"\n")
                p.stdin.flush()
                out=p.stdout.readline()
                assert out,line
                return out
            send("configure terminal")
            for i in range(n-3):
                send(f"ip route {ipaddress.IPv4Address(0xc6120000+i)}/32 10.0.12.2")
            start=clock()
            assert "Committed" in send("commit")
            commit=clock()
            p.stdin.close()
            assert p.wait(timeout=10)==0
        wait(lambda: cli("r1","show ip fib").count("table=254")==n,60)
        confirmed=clock()
        assert ip("r1","route").count("proto 242")==n-2
        assert cli("r1","show ip route").count("ifindex=")==n
        print("installed",n,"commit_ms",round((commit-start)*1000,3),
              "confirmed_ms",round((confirmed-start)*1000,3))
        sample()
        bench("show ip route")
        bench("show ip fib")
        if n==10000:
            import math
            for line in ("show interface link12","show ip route "+dest,"show ip fib "+dest):
                observations=[]
                for _ in range(100):
                    stamp=clock()
                    assert "ifindex=" in cli("r1",line)
                    observations.append((clock()-stamp)*1000)
                print("nos-cli process",line,"ms",*[round(sorted(observations)[math.ceil(p*100)-1],3) for p in (.5,.95,.99)])
            bench("show interface link12")
            bench("show ip route "+dest)
            for k in [1,4,16]:
                bench("show ip fib "+dest,k)
            # Leave a large response unread past the write deadline.
            with connect() as slow:
                slow.sendall(frame("show ip fib"))
                assert installed()
                time.sleep(5.5)
                chunks=[]
                while part:=slow.recv(65536):
                    chunks.append(part)
                buf=b"".join(chunks)
                assert 4<len(buf)<struct.unpack("!I",buf[:4])[0]+4
                print("slow response timeout",len(buf))
        start=clock()
        cli("r1","rollback")
        wait(lambda: cli("r1","show ip fib").count("table=254")==3,60)
        print("rollback_confirm_ms",round((clock()-start)*1000,3))
    ping()



with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    print(tag)
    try:
        main()
    finally:
        for p in procs.values():
            if p.poll() is None:
                p.kill()
                p.wait()
        for name in ns.values():
            if Path("/run/netns", name).exists():
                sp.check_call(["ip","netns","del",name])
        assert tag not in sp.check_output(["ip","netns","list"],text=True)
        print("removed",tag)
print("PASS",mode)
