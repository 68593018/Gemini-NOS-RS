"""Instrument only an exported T29 tree already patched by tools/t29/probe.py."""
from pathlib import Path
import sys

src = Path(sys.argv[1]) / "crates/router/forwarding/src"
for filename, replacements in {
    "lib.rs": [
        ("let version = sub.resync", 'eprintln!("T28 rib_scan 1"); let version = sub.resync'),
        ("let ready = sync", 'eprintln!("T28 rib_rows {}",rib.len()); let ready = sync'),
        ("let mut ops = vec![];", 'eprintln!("T28 fib_scan 1\\nT28 fib_compared {}",self.published.len()+fib.len()); let mut ops = vec![];'),
        ("self.writer.apply_batch(ops)?;", 'eprintln!("T28 fib_ops {}",ops.len()); self.writer.apply_batch(ops)?;'),
        ("self.report.stats.passes += 1;", 'eprintln!("T28 fw_writes {}",self.report.stats.writes-before); self.report.stats.passes += 1;'),
        ("self.notify(if ready", 'if ready {eprintln!("T28 fw_ready 1");} self.notify(if ready'),
        ("self.report.stats.losses += 1;", 'eprintln!("FW_LOSS {e:?}"); self.report.stats.losses += 1;'),
    ],
    "kernel.rs": [
        ("stats.dumps += 1;", 'eprintln!("T28 route_dump 1"); stats.dumps += 1;'),
    ],
}.items():
    p = src / filename
    data = p.read_text()
    for old, new in replacements:
        assert data.count(old) == 1
        data = data.replace(old, new)
    p.write_text(data)
