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
use nos_platform::data::*;
struct Rows;
struct Other;
struct Item;
impl TableSpec for Rows { type Key=u32; type Entry=Item; const NAME:&'static str="row"; }
impl TableSpec for Other { type Key=u32; type Entry=Item; const NAME:&'static str="row"; }
fn main(){
    let mut tables=Tables::new();
    let req=tables.require::<Rows>();
    let mut writer=tables.create::<Rows>().unwrap();
    let mut ready=tables.prepare().unwrap();
    let mut r=ready.reader(&req).unwrap();
    BODY
}
"""
cases = [
    ("control", "r.with_entry(&0,|v|v.is_some()).unwrap();", None),
    ("writer-clone", "let _=writer.clone();", "E0599"),
    ("writer-move", "let _owner=writer; writer.remove(&0).unwrap();", "E0382"),
    ("no-write", "r.upsert(0,Item);", "E0599"),
    ("no-elevation", "let _:WriteHandle<Rows>=r.into();", "E0277"),
    ("wrong-spec", "let _:Reader<Other>=r;", "E0308"),
    ("frozen", "ready.create::<Rows>();", "E0599"),
    ("consumed", "tables.create::<Rows>();", "E0382"),
    ("basic-only", "r.seek(&0, |_|{});", "E0599"),
    ("not-prefix", "r.longest_match(&0, |_|{});", "E0599"),
    ("no-clone", "r.get_cloned(&0);", "E0277"),
    ("escape", "let _=r.with_entry(&0,|v|v.unwrap());", "lifetime may not live long enough"),
    ("await", "let _=r.with_entry(&0,|v|async move {std::future::ready(()).await;v.is_some()});",
     "lifetime may not live long enough"),
    ("hash-unordered", "Tables::new().create_ordered::<Rows,_>(std::collections::HashMap::new());", "E0277"),
    ("tree-owner", "let w=Tables::new().create_ordered::<Rows,_>(std::collections::BTreeMap::new()).unwrap();", None),
    ("tree-no-clone", "let w=Tables::new().create_ordered::<Rows,_>(std::collections::BTreeMap::new()).unwrap(); w.clone();", "E0599"),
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
