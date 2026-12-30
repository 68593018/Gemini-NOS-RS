"""Instrument only the throwaway release source tree, after copying the plain binary."""
import sys
from pathlib import Path

root = Path(sys.argv[1]) / "crates"
route = "router/route/src/lib.rs"
fw = "router/forwarding/src/lib.rs"
cli = "syscomp/management/src/cli/"


def patch(path, old, new):
    f = root / path
    s = f.read_text()
    assert s.count(old) == 1, (path, old, s.count(old))
    f.write_text(s.replace(old, new))


def start(name):
    return f"let time_{name} = std::time::Instant::now();"


def stop(name):
    return f'eprintln!("T28 {name} {{}}", time_{name}.elapsed().as_nanos());'


def time_code(path, name, code):
    patch(path, code, start(name) + code + stop(name))


time_code(cli+"config.rs", "commit", "let next = c.commit(tx).map_err(error)?;")
time_code(route, "calculate", "let (rib, decisions) = select::calculate(rows, routes);")
time_code(route, "publish", "self.publish(rib)?;")
for path, kind, var, sort in [(route,"rib","rows","rows.sort_by_key(|e| e.destination);"),
                              (fw,"fib","v","v.sort_by_key(|e| e.path.destination);")]:
    code = (root/path).read_text()
    beg = "let mut "+var+" = "
    line = next(line.strip() for line in code.splitlines() if line.strip().startswith(beg))
    (root/path).write_text(code.replace(line, start(kind+"_copy")+line, 1))
    if sort in code:
        patch(path, sort, stop(kind+"_copy")+start(kind+"_sort")+sort+stop(kind+"_sort"))
    else:
        patch(path, "Ok("+var+")", stop(kind+"_copy")+"Ok("+var+")")
    f = cli + ("route.rs" if kind=="rib" else "forwarding.rs")
    s = "if rows.is_empty() && !args.is_empty() {"
    patch(f,s,start(kind+"_format")+s)
    s='    Ok(out.join("\\n"))\n}'
    patch(f,s,'    let result=out.join("\\n");'+stop(kind+"_format")+'Ok(result)\n}')
patch(fw,"let mut s = Snapshot::read(l, &mut self.report.stats).await?;",
      start("forward")+"let mut s = Snapshot::read(l, &mut self.report.stats).await?;")
patch(fw,"let mut fib = Fib::new();",start("confirm")+"let mut fib = Fib::new();")
patch(fw,"self.publish(fib)?;","self.publish(fib)?;"+stop("confirm")+stop("forward"))
for op, name in [("l.add_route(&r).await","add"),("l.delete_gateway_path(&old).await","delete")]:
    patch(fw,"match "+op+" {","match {"+start(name)+"let result="+op+";"+stop(name)+"result} {")
