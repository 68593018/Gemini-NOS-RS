"""Generate synthetic CLI bodies in an isolated build before the real length checks."""
from perf_build import BASE, compile_one, edit, unpack
from pathlib import Path
import tempfile


def build():
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        root=Path(tmp).resolve()/"boundary"
        unpack(root,BASE)
        session=root/"crates/management/src/session.rs"
        edit(session,"let result = self.execute(&m, &request.command, &mut query_ns).await;",'''
                    let result = match request.command.as_str() {
                        "body-limit" => Ok("x".repeat(RESPONSE/2)),
                        "body-over" => Ok("x".repeat(RESPONSE/2+1)),
                        "frame-near" => Ok("\\n".repeat(RESPONSE/2-128)),
                        "frame-over" => Ok("\\n".repeat(RESPONSE/2)),
                        _ => self.execute(&m, &request.command, &mut query_ns).await,
                    };''')
        compile_one(root,"boundary","-p nos-router","nos-router")


def run():
    from perf_lab import nos_lab,sandbox,R,connect,frame,receive,call,emit,resources,wait
    nos_lab.ROUTER=Path("target/perf-bin/boundary/nos-router").resolve()
    with sandbox() as lab:
        lab.start(R)
        fds=resources(lab)["fd"]
        with connect(lab.file(R,"sock")) as s:
            for cmd in ["body-limit","body-over","frame-near","frame-over"]:
                s.sendall(frame(cmd))
                if cmd=="frame-over":
                    assert s.recv(1)==b""
                    emit(case=cmd,eof=True)
                    break
                size=int.from_bytes(s.recv(4,2),"big")
                reply=receive(s)
                if cmd=="body-over":
                    assert reply["error"]=="output too large, narrow the query" and not reply["ok"]
                else:
                    assert reply["ok"] and len(reply["output"])==4194304-(128 if cmd=="frame-near" else 0)
                assert not reply["close"] and call(s,"show version")[0]["ok"]
                emit(case=cmd,bytes=size,body=len(reply["output"]),error=reply["error"],reusable=True)
        wait(lambda: resources(lab)["fd"]==fds)
        assert "nos-router" in lab.cli(R,"show version")
        lab.stop(R)


if __name__=="__main__":
    build()
