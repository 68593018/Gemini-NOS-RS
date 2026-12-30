"""Release diagnostic copy only. Normal builds contain no timings."""

from pathlib import Path
import shutil, sys

root = Path(sys.argv[1])
shutil.copy(Path(__file__).with_name("scale.rs"), root / "tools/route-scale.rs")
route = root / "crates/router/route/src/lib.rs"
fw = root / "crates/router/forwarding/src/lib.rs"


def patch(path, a, b):
    s = path.read_text()
    assert s.count(a) == 1, a
    path.write_text(s.replace(a, b))


def timer(name):
    return f"let t_{name}=std::time::Instant::now();"


def end(name):
    return f'eprintln!("T28 {name} {{}}",t_{name}.elapsed().as_nanos());'


def wrap(path, code, name):
    patch(path, code, timer(name) + code + end(name))


def around(path, start, stop, name):
    patch(path, start, timer(name) + start)
    patch(path, stop, stop + end(name))


around(
    fw,
    "let mut s = Snapshot::read(l, &mut self.report.stats).await?;",
    "self.publish(fib)?;",
    "forward",
)
wrap(
    root / "crates/syscomp/management/src/cli/config.rs",
    "let next = c.commit(tx).map_err(error)?;",
    "commit",
)
if sys.argv[2] == "A":
    wrap(
        route,
        "let table_version = changes.resync(|_, row| rows.push(row.clone()))?;",
        "locate",
    )
    wrap(route, "let (rib, decisions) = select::calculate(rows, routes);", "calculate")
    patch(
        route,
        "let mut ops = Vec::new();",
        timer("compare")
        + """
        eprintln!("T28 compared {}",self.published.len()+rib.len());
        let mut ops = Vec::new();""",
    )
    patch(route, "let count = ops.len();", end("compare") + "let count = ops.len();")
    patch(
        route,
        "// Never publish",
        'eprintln!("T28 candidates {}\\nT28 prefixes {}",routes.len(),rib.len()); // Never publish',
    )
    wrap(route, "self.writer.apply_batch(ops)?;", "publish")
    patch(
        route, "if count != 0 {", 'eprintln!("T28 published {count}"); if count != 0 {'
    )
else:
    exec(Path(__file__).with_name("probe_b.py").read_text())
patch(
    route,
    "v.report.rib_version = version;",
    'if count>0 {eprintln!("RIB_BATCH {version} {count}");} v.report.rib_version = version;',
)
patch(
    route,
    "if changed || dirty {",
    """if changed || dirty {
    eprintln!("SENSE {}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());""",
)
