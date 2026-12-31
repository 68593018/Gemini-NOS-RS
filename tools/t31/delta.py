"""Instrument an archive only. Isolate decision time by pausing at Linux calls."""

import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
path = root / "crates/network/interface/src/reconcile.rs"
s = path.read_text()
i = s.index("    pub(super) async fn apply(")
j = s.index("    pub(super) fn confirm", i)
body = s[i:j]
start = body.index(" {\n") + 3
# Single-threaded bench, one serial manager. Exclude each whole Linux
# future (including strict address guard), observation drain and write result.
body = body[:start] + """
        let started = std::time::Instant::now();
        EXCLUDED.store(0,std::sync::atomic::Ordering::Relaxed);
""" + body[start:]
body, count = re.subn(
    r"linux\.(?:add_address|delete_address|set_up|set_mtu)\(.*?\)\.await",
    r"pause!(\g<0>)",
    body,
    flags=re.S,
)
assert count == 4, count
body = body.replace("self.drain(events)?;", "pause!(self.drain(events))?;")
end = (
    "self.discover(sockets).await"
    if sys.argv[2] == "A"
    else "Ok(())\n    }\n\n    async fn ensure_address"
)
assert body.count(end) == 1
body = body.replace(
    end,
    """let ns=started.elapsed().as_nanos() as u64 - EXCLUDED.load(std::sync::atomic::Ordering::Relaxed);
        eprintln!("DECISION {ns}");
        """
    + end,
)
s = s[:i] + body + s[j:]
s = s.replace(
    "self.status.send_modify(|s| s.writes += 1);",
    "pause!(self.status.send_modify(|s| s.writes += 1));",
)
path.write_text("""
static EXCLUDED:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
macro_rules! pause {($expression:expr)=>{{
    let t=std::time::Instant::now();
    let value=$expression;
    EXCLUDED.fetch_add(t.elapsed().as_nanos() as u64,std::sync::atomic::Ordering::Relaxed);
    value
}}}
""" + s)
