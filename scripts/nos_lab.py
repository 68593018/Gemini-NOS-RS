"""One-shot lab operations, no resident supervisor."""
import argparse
import os
from pathlib import Path
import signal
import subprocess as sp
import time
from nos_env import Env, NODES

BIN = Path(__file__).resolve().parents[1]/"target/release"
ROUTER = BIN/"nos-router"
CLIENT = BIN/"nos-cli"


def wait(condition, seconds=20):
    end=time.monotonic()+seconds
    while not condition():
        if time.monotonic() >= end:
            raise TimeoutError(str(condition))
        time.sleep(.005)


class Lab(Env):
    def __init__(self, root, create=False):
        super().__init__(root,create)
        self.children={}
        self.offset={}

    def file(self,node,ext):
        return self.root/f"{node}.{ext}"

    def log(self,node):
        return self.file(node,"log").read_text()[self.offset.get(node,0):]

    runtime_args = ()

    def args(self,node):
        return self.execute(node,str(ROUTER),*self.runtime_args,"--socket",str(self.file(node,"sock")),
                            "--startup",str(self.file(node,"bin")),"--enable-forwarding")

    def command(self,node):
        # Drop network administration even when the harness runs under sudo.
        return ["setpriv","--bounding-set=-net_admin",str(CLIENT),"--socket",str(self.file(node,"sock"))]

    def cli(self,node,lines,ok=True):
        batch="\n" in lines
        result=sp.run(self.command(node)+([] if batch else ["-c",lines]),text=True,
                      input=lines if batch else None,capture_output=True,timeout=60)
        if (result.returncode==0)!=ok:
            raise RuntimeError((node,lines[:100],result.returncode,result.stderr))
        return (result.stdout if ok else result.stderr).strip()

    def pid(self,node):
        path=self.file(node,"pid")
        if not path.exists():
            return None
        pid,stamp=path.read_text().split()
        proc=Path("/proc",pid)
        try:
            if (proc/"stat").read_text().split()[21]!=stamp:
                return None
            if not (proc/"ns/net").samefile(Path("/run/netns",self.ns[node])):
                return None
            if (proc/"exe").readlink().name not in ("nos-router","nos-router (deleted)"):
                return None
            return int(pid)
        except FileNotFoundError:
            return None

    def start(self,node):
        if self.pid(node):
            raise RuntimeError(f"{node} already running")
        log=self.file(node,"log")
        self.offset[node]=len(log.read_text()) if log.exists() else 0
        start=time.monotonic()
        with log.open("a") as output:
            p=sp.Popen(self.args(node),stdin=sp.DEVNULL,stdout=output,stderr=sp.STDOUT,start_new_session=True)
        self.children[node]=p

        def listening():
            if p.poll() is not None:
                raise RuntimeError(self.log(node))
            return "listening_us=" in self.log(node)

        wait(listening)
        stamp=Path(f"/proc/{p.pid}/stat").read_text().split()[21]
        self.file(node,"pid").write_text(f"{p.pid} {stamp}\n")
        assert self.pid(node)==p.pid
        version=self.cli(node,"show version")
        assert version.startswith("nos-router ")
        print(node,"pid",p.pid,version,"cli_ms",round((time.monotonic()-start)*1000,3))

    def stop(self,node,sig=signal.SIGTERM):
        pid=self.pid(node)
        if not pid:
            return
        descriptor=os.pidfd_open(pid)
        try:
            if self.pid(node)!=pid:
                raise RuntimeError("process changed")
            signal.pidfd_send_signal(descriptor,sig)
        finally:
            os.close(descriptor)
        if node in self.children:
            status=self.children.pop(node).wait(timeout=60)
            assert status==(-9 if sig==signal.SIGKILL else 0),(status,self.log(node))
        else:
            wait(lambda: not self.pid(node),60)
        self.file(node,"pid").unlink()
        if sig!=signal.SIGKILL:
            assert not self.file(node,"sock").exists()
            assert "remaining_tasks=0" in self.log(node)
        print(node,"stopped",sig.name)


if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("action",choices=["start","stop","status","log"])
    parser.add_argument("directory",type=Path)
    parser.add_argument("node",choices=(*NODES,"all"),default="all",nargs="?")
    args=parser.parse_args()
    lab=Lab(args.directory)
    for node in NODES if args.node=="all" else [args.node]:
        if args.action=="start":
            lab.start(node)
        elif args.action=="stop":
            lab.stop(node)
        elif args.action=="log":
            print(lab.log(node))
        else:
            print(node,lab.pid(node),lab.cli(node,"show system status") if lab.pid(node) else "offline")
