"""Exercise the real CLI pipe client with a controlled Unix peer."""
import json
from pathlib import Path
import select
import socket
import struct
import subprocess as sp
import tempfile
import sys
sys.path.insert(0,"scripts")
from perf_uds import receive_frame

with tempfile.TemporaryDirectory() as d, socket.socket(socket.AF_UNIX) as server:
    path=str(Path(d)/"test.sock")
    server.bind(path)
    server.listen()
    server.settimeout(3)
    for case in ("normal","error","eof","id","broken-pipe"):
        p=sp.Popen(["target/t33/B/nos-cli","--socket",path,"-c","show ip route"],
            stdout=sp.PIPE,stderr=sp.PIPE)
        with server.accept()[0] as conn:
            req=receive_frame(conn)
            def send(output,more=False,error=None,delta=0):
                data=json.dumps(dict(id=req["id"]+delta,output=output,more=more,
                    ok=error is None,error=error,close=False,query_ns=0,execute_ns=0)).encode()
                conn.sendall(struct.pack("!I",len(data))+data)
            send("first",True)
            assert select.select([p.stdout],[],[],2)[0]
            assert p.stdout.readline()==b"first\n" and p.poll() is None
            if case=="normal":
                send("last")
            elif case=="error":
                send("",error="RIB unavailable")
            elif case=="id":
                send("wrong",delta=1)
            elif case=="broken-pipe":
                p.stdout.close()
                send("another",True)
                conn.settimeout(2)
                assert not conn.recv(1)
        p.wait(timeout=3)
        err=p.stderr.read()
        if case=="normal":
            assert p.returncode==0 and p.stdout.read()==b"last\n"
        else:
            assert p.returncode!=0
            if case=="error":
                assert b"RIB unavailable" in err
        print("PASS",case,p.returncode,repr(err))
