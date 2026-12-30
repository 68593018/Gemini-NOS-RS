"""As in t21-build.py, time guards only in a disposable source archive."""
from pathlib import Path
import shutil
import subprocess as sp
from tempfile import TemporaryDirectory

with TemporaryDirectory() as tmp:
    root = Path(tmp)
    with sp.Popen(["git","archive","HEAD","Cargo.lock","Cargo.toml","crates","tools","products"],stdout=sp.PIPE) as proc:
        sp.run(["tar","-xC",tmp],stdin=proc.stdout,check=True)
        assert proc.wait()==0
    data = root/"crates/platform/src/data"
    with (data/"mod.rs").open("a") as f:
        f.write("""
thread_local!{static READ_NS:std::cell::Cell<u128>=const{std::cell::Cell::new(0)};}
pub fn read_time()->u128{READ_NS.take()}
struct Timer(std::time::Instant);
impl Drop for Timer {fn drop(&mut self){READ_NS.set(self.0.elapsed().as_nanos())}}
""")
    for file,guard,n in [("reader.rs","let state = self.read()?;",4),
                         ("subscription.rs","let state = self.reader.read()?;",2)]:
        path=data/file
        text=path.read_text()
        assert text.count(guard)==n
        path.write_text(text.replace(guard,guard+"let _timer=super::Timer(std::time::Instant::now());"))
    example=root/"tools/t28/index.rs"
    text=example.read_text()
    for old,new in [
        ("elapsed += (end - t).as_nanos();","let _ = t;"),
        ("reads += 1;","reads += 1; elapsed+=nos_platform::data::read_time();"),
        ('if query != "lpm" {','if total>0 {'), ("{label}_callback","{label}_read_guard"),
        ("let mut writes = vec![];", "let mut writes=vec![];let mut waits=vec![];let mut held=vec![];nos_platform::data::metrics::profile();"),
        ("writes.push(t.elapsed().as_nanos());", """writes.push(t.elapsed().as_nanos());
            let [wait,hold,..]=nos_platform::data::metrics::profile();
            waits.push(wait as u128);held.push(hold as u128);"""),
        ('[("writer", writes), ("read", times)]','[("wait",waits),("held",held),("writer", writes), ("read", times)]')]:
        assert text.count(old)==1,old
        text=text.replace(old,new)
    example.write_text(text)
    sp.run(["cargo","build","--locked","--release","-p","nos-router","--example","storage28",
            "--features","nos-platform/bench-profile"],cwd=tmp,check=True)
    shutil.copy2(root/"target/release/examples/storage28","target/t28/locks")
