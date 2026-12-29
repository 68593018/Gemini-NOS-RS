"""Shared RS-T13 length-prefixed test client."""
import json
import socket
import struct
import time


def connect(path="r1.sock"):
    s=socket.socket(socket.AF_UNIX)
    s.settimeout(12)
    s.connect(str(path))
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
