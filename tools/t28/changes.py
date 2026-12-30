"""Emit actual change batches on disposable copies. Never use these binaries for timing."""
from pathlib import Path
import sys
import subprocess as sp
import tempfile
import shutil

for label, rev in [("A","aa357ea622226428526f5c94fc42387854f57d43"),("B",sys.argv[1])]:
    with tempfile.TemporaryDirectory() as tmp:
        root=Path(tmp)
        with sp.Popen(["git","archive",rev,"crates","Cargo.lock","Cargo.toml","products","tools"], stdout=sp.PIPE) as p:
            sp.run(["tar","-xC",tmp],stdin=p.stdout,check=True)
            assert p.wait()==0
        for business in ("route","forwarding"):
            f=root/"crates/router"/business/"src/lib.rs"
            s=f.read_text()
            op="self.writer.apply_batch(ops)?;"
            assert s.count(op)==1
            s=s.replace(op,'''let keys:Vec<_> = ops.iter().map(|op|match op {
                Mutation::Remove(k)=>("remove",*k),
                Mutation::Upsert(k,_)=>("upsert",*k),
                _=>unreachable!()
            }).collect();
            let result=self.writer.apply_batch(ops)?;
            assert!(result.iter().all(|outcome|matches!(outcome,
              nos_platform::data::Outcome::Upserted(_) | nos_platform::data::Outcome::Removed(_))));
            eprintln!("OPS '''+business+''' {:?}",keys);''')
            if business=="forwarding":
                assert s.count("self.writer.remove(&p)?;")==1
                s=s.replace("self.writer.remove(&p)?;",'''if self.writer.remove(&p)?.is_some(){
                    eprintln!("OPS forwarding {:?}",[("remove",p)]);
                }''')
                reader="self.table" if label=="A" else "self.table.ordered()"
                assert s.count("Ok(v)")==1
                s=s.replace("Ok(v)",'eprintln!("OPS version {}",'+reader+'.version()?);Ok(v)')
            f.write_text(s)
        sp.run(["cargo","build","--release","--locked","-p","nos-router","--bin","nos-router"],cwd=root,check=True)
        out=Path("target/t28")/(label+"-changes")
        out.mkdir(exist_ok=True)
        shutil.copy2(root/"target/release/nos-router",out/"nos-router")
