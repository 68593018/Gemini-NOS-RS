"""Inject diagnostic timers only in a disposable copy of a committed release."""
from pathlib import Path
import subprocess as sp
import sys
import tempfile

out = Path(sys.argv[1]).resolve()
out.mkdir(exist_ok=True,parents=True)


def patch(file, old, new):
    p=root/"crates"/file
    source=p.read_text()
    assert source.count(old)==1,(file,old)
    p.write_text(source.replace(old,new))


def timed(path,code,name):
    patch(path, code,'let time27=std::time::Instant::now();'+code+
          ' eprintln!("T27 '+name+' {}",time27.elapsed().as_nanos());')


with tempfile.TemporaryDirectory() as d:
    root=Path(d)
    with sp.Popen(["git","archive","HEAD","Cargo.toml","Cargo.lock","crates","products","tools"],stdout=sp.PIPE) as git:
        sp.run(["tar","-xC",d],stdin=git.stdout,check=True)
        assert git.wait()==0
    timed("syscomp/management/src/cli/config.rs","let next = c.commit(tx).map_err(error)?;","commit")
    timed("platform/src/config/tables/transaction.rs", """for plan in &plans {
                plan.record(subs, version, wake);
            }""","register")
    timed("router/route/src/lib.rs","let (rib, decisions) = select::calculate(rows, routes);","calculate")
    timed("router/route/src/lib.rs","self.publish(rib)?;","rib_publish")
    for expression,label in (("l.add_route(&r).await","add"),("l.delete_gateway_path(&old).await","delete")):
        patch("router/forwarding/src/lib.rs","match "+expression+" {",
              'match {let start27=std::time::Instant::now();let result='+expression+
              ';eprintln!("T27 '+label+' {}",start27.elapsed().as_nanos()); result} {')
    timed("network/interface/src/reconcile.rs","self.outcome(name, linux.set_mtu(i, m).await)?;","set_mtu")
    sp.run(["cargo","build","--locked","--release","-p","nos-router"],cwd=root,check=True)
    import shutil
    shutil.copy2(root/"target/release/nos-router",out/"nos-router")
