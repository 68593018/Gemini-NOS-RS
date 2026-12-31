"""Instrument copies only. Reply suffix contains parse/validate/dispatch ns."""
from pathlib import Path
import subprocess as sp
import tempfile
import shutil

out = Path("target/t32").resolve()
for tag, rev in [("AT","da47470"),("BT","HEAD")]:
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        with sp.Popen(["git","archive",rev,"Cargo.toml","Cargo.lock","crates","products","tools"],stdout=sp.PIPE) as p:
            sp.run(["tar","-xC",temp],stdin=p.stdout,check=True)
        cli = root/"crates/syscomp/management/src/cli"
        mod = cli/"mod.rs"
        now = "std::time::Instant::now()"
        def edit(file, old, new):
            s=file.read_text()
            assert s.count(old)==1, old
            file.write_text(s.replace(old,new))
        edit(mod,"if line.chars()",f"let start={now}; if line.chars()")
        if tag=="AT":
            route = cli/"route.rs"
            edit(mod,"route::show(&m.queries.route, rest, ns)",'''{
                let parsed=start.elapsed().as_nanos();
                let tick=std::time::Instant::now();
                route::show(&m.queries.route, rest, ns,parsed,tick)
            }''')
            edit(mod,'&["status"], ns)?);\n                #[cfg(feature = "forwarding")]','&["status"], ns,0,std::time::Instant::now())?);\n                #[cfg(feature = "forwarding")]')
            edit(route,"ns: &mut u64) -> Output {","ns:&mut u64,parsed:u128,tick:std::time::Instant)->Output{let dispatch=tick.elapsed().as_nanos();")
            edit(route,"let p = prefix(p)?;",'''let check=std::time::Instant::now();let p=prefix(p)?;
            let validation=check.elapsed().as_nanos();
            out.push(format!("TRACE {parsed} {validation} {dispatch}"));''')
        else:
            route=root/"crates/router/route/src/cli.rs"
            edit(mod,"let (action, values)",f"let parsed=start.elapsed().as_nanos();let check={now};let (action, values)")
            edit(mod,"let args = values.as_slice();",f"let validation=check.elapsed().as_nanos();let tick={now};let args=values.as_slice();")
            edit(mod,"&m.config.routes,","&m.config.routes,parsed,validation,tick,")
            edit(route,"candidate: Option<&mut Candidate>,","parsed:u128,validation:u128,tick:std::time::Instant,candidate: Option<&mut Candidate>,")
            edit(route,"use Handler::*;","let dispatch=tick.elapsed().as_nanos();use Handler::*;")
            edit(route,"show(q, Some(Prefix::new(*ip, *len)?), false, ns)",'''show(q, Some(Prefix::new(*ip, *len)?), false, ns).map(|s|format!("{s}\\nTRACE {parsed} {validation} {dispatch}"))''')
        target=out/"trace-build"
        sp.run(["cargo","build","--locked","--offline","--release","-p","nos-router","--target-dir",target],cwd=root,check=True)
        (out/tag).mkdir(exist_ok=True)
        shutil.copy(target/"release/nos-router",out/tag)
