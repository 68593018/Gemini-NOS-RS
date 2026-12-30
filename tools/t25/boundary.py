"""Verify the intended diagnostic, not just a failing compiler exit status."""
import json
from pathlib import Path
import subprocess as sp
import tempfile

build = sp.check_output(["cargo", "build", "--locked", "-p", "nos-platform",
                         "--message-format=json"], text=True)
search = ["-Ldependency="+str(Path(f).parent) for event in map(json.loads, build.splitlines())
          for f in event.get("filenames", []) if f.endswith((".rlib", ".so"))]
library, = [f for event in map(json.loads, build.splitlines())
            if event.get("target", {}).get("name") == "nos_platform"
            for f in event["filenames"] if f.endswith(".rlib")]
code = """
#![allow(dead_code, unused_variables, unused_mut)]
use nos_platform::{config::tables::*,data::*};
struct Rows;
impl TableSpec for Rows { type Key=u32; type Entry=u64; const NAME:&'static str="test"; }
async fn probe(table:ConfigTable<Rows>,center:ConfigCenter) {
    let mut sub=table.subscribe(std::num::NonZeroUsize::MIN).unwrap();
    BODY
}
fn main(){}
"""
cases = [
    ("control", "let _:SubscriptionUpdate<u32>=sub.next().await.unwrap();",None),
    ("wrong-key","let _:SubscriptionUpdate<String>=sub.next().await.unwrap();","E0308"),
    ("no-reader","let _=table.reader;","E0616"),
    ("no-writer","let _=center.instance;","E0616"),
    ("no-slot","let _=sub.slot;","E0616"),
    ("no-raw","let _:PublicSubscription<Rows>=sub;","E0308"),
    ("no-sub-reader","let _=sub.reader;","E0616"),
    ("no-double-wait","let a=sub.next();let b=sub.next();drop(a);","E0499"),
    ("no-async-visit","sub.resync(|_,_|async {Ok(())});","E0308"),
]
with tempfile.TemporaryDirectory() as tmp:
    for name, body, expected in cases:
        src = Path(tmp)/"check.rs"
        src.write_text(code.replace("BODY", body))
        result = sp.run(["rustc", "--edition=2024", "--emit=metadata", "--out-dir", tmp,
                         "--extern", "nos_platform="+library, *search,
                         str(src)], text=True, capture_output=True)
        print(name, body, result.stderr)
        if expected:
            assert result.returncode != 0 and expected in result.stderr, name
        else:
            assert result.returncode == 0
        print("PASS", name)
