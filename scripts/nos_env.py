"""Disposable, namespace-local Router lab. Only host addresses are configured here."""
import argparse
import os
from pathlib import Path
import re
import subprocess as sp
import uuid

NODES = ("r1", "r2", "r3")
HOSTS = {"a": "192.168.1.10", "b": "192.168.3.10"}


class Env:
    def __init__(self, root, create=False):
        if os.geteuid() != 0:
            raise PermissionError("run the lab under sudo")
        self.root = Path(root).absolute()
        if create:
            self.root.mkdir(mode=0o700)
        info = self.root.lstat()
        if self.root.is_symlink() or info.st_uid != 0 or info.st_mode & 0o077:
            raise PermissionError("expected root-owned private lab directory")
        self.marker = self.root / "lab.id"
        if create:
            self.marker.write_text("t14-" + uuid.uuid4().hex)
        tag = self.marker.read_text()
        if not re.fullmatch("t14-[0-9a-f]{32}", tag):
            raise ValueError("invalid lab identifier")
        self.ns = {n: tag+n for n in ("a", *NODES, "b")}

    def ip(self, node, args):
        return sp.check_output(["ip", "-n", self.ns[node], *args.split()], text=True).strip()

    def execute(self, node, *args):
        return ["ip", "netns", "exec", self.ns[node], *args]

    def setup(self):
        print("namespaces", self.ns)
        try:
            for name in self.ns.values():
                sp.check_call(["ip", "netns", "add", name])
            for x,a,y,b in [("a","eth0","r1","lan"), ("r1","link12","r2","link21"),
                            ("r2","link23","r3","link32"), ("r3","lan","b","eth0")]:
                self.ip(x, f"link add {a} type veth peer name {b} netns {self.ns[y]}")
            for node, addr in HOSTS.items():
                self.ip(node,"link set eth0 up")
                self.ip(node,f"addr add {addr}/24 dev eth0")
                self.ip(node,f"route add default via {addr[:-1]}")
        except BaseException:
            self.destroy()
            raise

    def destroy(self):
        for name in self.ns.values():
            if Path("/run/netns",name).exists():
                if sp.check_output(["ip","netns","pids",name]).strip():
                    raise RuntimeError(f"stop processes in {name} first")
                sp.check_call(["ip","netns","del",name])
        assert not any(Path("/run/netns",n).exists() for n in self.ns.values())
        print("removed namespaces", self.marker.read_text())


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("action", choices=["create","destroy"])
    parser.add_argument("directory",type=Path)
    args=parser.parse_args()
    lab=Env(args.directory,args.action=="create")
    if args.action=="create":
        lab.setup()
    else:
        lab.destroy()
