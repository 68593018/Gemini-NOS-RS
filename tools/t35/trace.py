"""Supplement T30 diagnostic clocks in the throwaway export only."""

import sys
from pathlib import Path

root = Path(sys.argv[1]) / "crates"
data = root / "platform/src/data"
route = root / "router/route/src/lib.rs"
fw = root / "router/forwarding/src/lib.rs"
interface = root / "network/interface/src/lib.rs"
cli = root / "syscomp/management/src"


def patch(path, old, new):
    text = path.read_text()
    assert text.count(old) == 1, old
    path.write_text(text.replace(old, new))


def mark(label):
    return (
        'eprintln!("T28 ' + label + ' {}",std::time::SystemTime::now()'
        ".duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());"
    )


for path, old, name in [
    (route, "version=next?;", "refresh"),
    (route, "self.writer.apply_batch(ops)?;", "rib"),
    (interface, "self.writer.apply_batch(ops)?;", "interface"),
    (fw, "self.writer.apply_batch(ops)?;", "fib"),
    (cli / "cli/config.rs", "let next = c.commit(tx).map_err(error)?;", "committed"),
]:
    patch(path, old, old + mark(name))

# Same guard interval as T33. Record the client-facing page separately.
with (data / "mod.rs").open("a") as out:
    out.write("""
thread_local!{static T33:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};}
pub fn lock_ns33()->u64{T33.take()}
""")
patch(
    data / "reader.rs",
    "let empty = match bounds",
    "let acquired=std::time::Instant::now();let empty = match bounds",
)
patch(
    data / "reader.rs",
    "        Ok(count)",
    """        let ns=acquired.elapsed().as_nanos() as u64;
        drop(state);
        super::T33.set(ns);
        Ok(count)""",
)
old = "let (output, next) = read(after, PAGE_SIZE, ns)?;"
patch(
    cli / "session.rs",
    old,
    "let t=Instant::now();let before=*ns;"
    + old
    + """
let read_ns=*ns-before;
eprintln!("PAGE33 {} {} {}",nos_platform::data::lock_ns33(),read_ns,(t.elapsed().as_nanos() as u64).saturating_sub(read_ns));""",
)
