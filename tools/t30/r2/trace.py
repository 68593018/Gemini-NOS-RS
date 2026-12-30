"""Diagnostic export only. Emit totals once per chunk and tie clocks by version."""

import sys
from pathlib import Path

root = Path(sys.argv[1]) / "crates"
route = root / "router/route/src/lib.rs"
fw = root / "router/forwarding/src/lib.rs"
kernel = fw.with_name("kernel.rs")


def patch(file, old, new):
    data = file.read_text()
    assert data.count(old) == 1, old
    file.write_text(data.replace(old, new))


stamp = "std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()"
patch(
    route,
    "self.writer.apply_batch(ops)?;",
    f'let issued={stamp}; self.writer.apply_batch(ops)?; eprintln!("T28 issued {{issued}}");',
)
patch(
    route,
    "v.report.rib_version = version;",
    'if count>0 {eprintln!("RIB_BATCH {version} {count}");} v.report.rib_version = version;',
)
config = root / "syscomp/management/src/cli/config.rs"
old = "let next = c.commit(tx).map_err(error)?;"
patch(
    config,
    old,
    "let begin=std::time::Instant::now();"
    + old
    + 'eprintln!("T28 commit {}",begin.elapsed().as_nanos());',
)
patch(
    fw,
    "=>{version=v;dirty.keys.extend(keys);}",
    '=>{eprintln!("T28 sensed {}",' + stamp + ");version=v;dirty.keys.extend(keys);}",
)
patch(
    fw,
    "self.report.stats.overflows+=1;",
    'eprintln!("T28 overflow 1"); self.report.stats.overflows+=1;',
)
patch(
    fw,
    "self.report.stats.losses += 1;",
    'eprintln!("FW_LOSS {e:?}"); self.report.stats.losses += 1;',
)
patch(
    fw,
    "self.notify(if ready",
    'if ready && self.report.stats.passes>0 {eprintln!("T28 fw_ready 1");} self.notify(if ready',
)
patch(
    fw,
    "fn full(&self, d: &mut Dirty) -> Result<(), Error> {",
    'fn full(&self, d: &mut Dirty) -> Result<(), Error> {eprintln!("T28 rib_scan 1\\nT28 fib_scan 1");',
)
patch(kernel, "stats.dumps += 1;", 'eprintln!("T28 route_dump 1"); stats.dumps += 1;')
patch(
    fw,
    "let mut outcomes = vec![];",
    "let (mut lookup,mut diff,mut ack)=(0u128,0u128,0u128);let before=self.report.stats.writes;let mut outcomes=vec![];",
)
patch(
    fw,
    "let desired = match rib",
    "let start=std::time::Instant::now();let desired = match rib",
)
patch(
    fw,
    "let op = operation(desired.as_ref(), old.as_ref());",
    "lookup+=start.elapsed().as_nanos(); let t=std::time::Instant::now();let op=operation(desired.as_ref(),old.as_ref());diff+=t.elapsed().as_nanos();",
)
patch(
    fw,
    "let reply = op.send(l).await;",
    "let reply={let t=std::time::Instant::now();let r=op.send(l).await;ack+=t.elapsed().as_nanos();r};",
)
patch(
    fw,
    "self.publish(ops)?;",
    """let changed=ops.len();let t=std::time::Instant::now(); self.publish(ops)?;
let publish=t.elapsed().as_nanos();
eprintln!("T28 lookup {lookup}\\nT28 diff {diff}\\nT28 ack {ack}\\nT28 fib_publish {publish}\\nT28 fib_ops {changed}\\nT28 fw_writes {}\\nT28 keys {}",self.report.stats.writes-before,outcomes.len());""",
)
