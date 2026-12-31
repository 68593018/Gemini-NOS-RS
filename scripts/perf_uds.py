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


def receive_frame(s):
    def read(n):
        data=bytearray()
        while len(data)<n:
            b=s.recv(n-len(data))
            assert b,"unexpected EOF"
            data.extend(b)
        return data
    size,=struct.unpack("!I",read(4))
    return json.loads(read(size))


def receive(s):
    # Legacy assertions need the full text. Only this test adapter joins frames.
    reply=receive_frame(s)
    if not reply.get("more"):
        return reply
    request_id=reply["id"]
    lines=[]
    while reply.get("more"):
        assert reply["ok"] and not reply["close"] and reply["output"]
        lines.append(reply["output"])
        reply=receive_frame(s)
        assert reply["id"]==request_id
    if reply["output"]:
        lines.append(reply["output"])
    reply["output"]="\n".join(lines)
    return reply


def incomplete(data):
    """No terminal response was delivered (partial legacy frame or streamed pages)."""
    offset=0
    while len(data)-offset>=4:
        size,=struct.unpack_from("!I",data,offset)
        offset+=4
        if offset+size>len(data):
            return True
        part=json.loads(data[offset:offset+size])
        if not part.get("more"):
            return False
        offset+=size
    return len(data)>4


def call(s,line,i=1):
    start=time.perf_counter_ns()
    s.sendall(frame(line,i))
    r=receive(s)
    assert r["id"]==i and r["ok"],r
    return r,time.perf_counter_ns()-start
