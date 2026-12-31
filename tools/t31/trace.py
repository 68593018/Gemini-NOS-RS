"""Diagnostic-only clocks in archived source trees."""

from pathlib import Path
import sys

root = Path(sys.argv[1]) / "crates"
lib = root / "network/interface/src/lib.rs"
conn = root / "platform/src/linux/connection.rs"
fw = root / "router/forwarding/src/lib.rs"
p = Path(sys.argv[1]) / "tools/t31/bench.rs"
stamp = "std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()"


def patch(path, old, new):
    s = path.read_text()
    assert s.count(old) == 1, old
    path.write_text(s.replace(old, new))


def mark(label):
    return 'eprintln!("T31 ' + label + ' {}",' + stamp + ");"


patch(p, "let t = Instant::now();", mark("commit") + "let t = Instant::now();")
patch(lib, "self.version = version", "{" + mark("sense") + "self.version = version}")
patch(
    lib,
    "self.writer.apply_batch(ops)?;",
    mark("publishing") + "self.writer.apply_batch(ops)?;" + mark("published"),
)
patch(
    fw, "self.writer.apply_batch(ops)?;", "self.writer.apply_batch(ops)?;" + mark("fib")
)
patch(conn, "self.pending = true;", mark("send") + "self.pending = true;")
conn.write_text(
    conn.read_text().replace(
        "self.pending = false;", mark("reply") + "self.pending = false;"
    )
)
patch(
    root / "router/route/src/lib.rs",
    "self.writer.apply_batch(ops)?;",
    "self.writer.apply_batch(ops)?;" + mark("rib"),
)
