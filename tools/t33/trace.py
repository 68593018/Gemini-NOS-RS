"""Build instrumented copies only. Never edit the working tree or the normal binaries."""
from pathlib import Path
import shutil
import subprocess as sp
import tempfile

out=Path("target/t33").resolve()
target=out/"trace-build"

def edit(path,old,new):
    text=path.read_text()
    assert text.count(old)==1,(path,old)
    path.write_text(text.replace(old,new))

for tag,rev in (("AT","e11e651"),("BT","HEAD")):
    with tempfile.TemporaryDirectory() as tmp:
        root=Path(tmp)
        with sp.Popen(["git","archive",rev,"Cargo.toml","Cargo.lock","crates","products","tools"],stdout=sp.PIPE) as p:
            sp.run(["tar","-xC",tmp],stdin=p.stdout,check=True)
        data=root/"crates/platform/src/data"
        with (data/"mod.rs").open("a") as f:
            f.write("""
thread_local!{static T33:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};}
pub fn lock_ns33()->u64{T33.take()}
""")
        edit(data/"reader.rs","let empty = match bounds","let acquired=std::time::Instant::now();let empty = match bounds")
        edit(data/"reader.rs","        Ok(count)","""        let ns=acquired.elapsed().as_nanos() as u64;
        drop(state);
        super::T33.set(ns);
        Ok(count)""")
        src=root/"crates/syscomp/management/src"
        edit(src/"transport.rs","let bytes = serde_json::to_vec(value)?;", "let start=std::time::Instant::now();let bytes = serde_json::to_vec(value)?;")
        edit(src/"transport.rs","s.write_all(&bytes).await","""s.write_all(&bytes).await?;
        if bytes.len()>500{eprintln!("SEND33 {} {}",bytes.len(),start.elapsed().as_nanos());}
        Ok(())""")
        if tag=="AT":
            edit(src/"session.rs","let mut r = Response {","""if matches!(request.command.as_str(),"show ip route"|"show ip fib"){
                let total=started.elapsed().as_nanos() as u64;
                eprintln!("PAGE33 {} {} {}",nos_platform::data::lock_ns33(),query_ns,total.saturating_sub(query_ns));
            }
            let mut r = Response {""")
        else:
            edit(src/"session.rs","let (output, next) = read(after, PAGE_SIZE, ns)?;","""let t=Instant::now();
            let before=*ns;
            let (output,next)=read(after,PAGE_SIZE,ns)?;
            let total=t.elapsed().as_nanos() as u64;
            let read_ns=*ns-before;
            eprintln!("PAGE33 {} {} {}",nos_platform::data::lock_ns33(),read_ns,total.saturating_sub(read_ns));""")
            examples=root/"products/router/examples"
            examples.mkdir(exist_ok=True)
            shutil.copy("tools/t33/memory.rs",examples/"memory33.rs")
        def build(*args):
            sp.run(["cargo","build","--locked","--release","--offline","-p","nos-router",
                    "--target-dir",target,*args],cwd=root,check=True)
        build("--bin","nos-router")
        (out/tag).mkdir(exist_ok=True)
        shutil.copy(target/"release/nos-router",out/tag)
        if tag=="BT":
            build("--example","memory33")
            shutil.copy(target/"release/examples/memory33",out)
