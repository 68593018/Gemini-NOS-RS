"""Use actual product dependency artifacts. Only expected diagnostics count."""
import json
from pathlib import Path
import subprocess as sp
import tempfile

build = sp.check_output(["cargo", "build", "--locked", "-p", "nos-router",
                         "--message-format=json"], text=True)
args = []
for event in map(json.loads, build.splitlines()):
    for artifact in event.get("filenames", []):
        if artifact.endswith((".rlib", ".so")):
            args.append("-Ldependency=" + str(Path(artifact).parent))
        if artifact.endswith(".rlib") and event["target"]["name"] in {
                "nos_route", "nos_interface", "nos_forwarding", "nos_management"}:
            args.extend(["--extern", event["target"]["name"] + "=" + artifact,
                         "-Ldependency=" + str(Path(artifact).parent)])
source = """
#![allow(unused, dead_code)]
fn check(i: nos_interface::Query, r: nos_route::Query, c: nos_management::Configuration) {
    BODY
}
fn main() {}
"""
with tempfile.TemporaryDirectory() as tmp:
    for label, body, code in [
        ("control", "let _ = nos_forwarding::Input { table:r.reader().clone(), status:r.subscribe() };", None),
        ("wrong-reader", "let _ = nos_forwarding::Input { table:i.reader().clone(), status:r.subscribe() };", "E0308"),
        ("wrong-config", "let _ = nos_route::Manager::prepare(&c.interfaces, todo!());", "E0308"),
        ("missing-upstream", "let _ = nos_route::Manager::prepare(&c.routes);", "E0061"),
        ("no-writer", "let _ = i.reader().remove(&String::new());", "E0599"),
    ]:
        path = Path(tmp) / "input.rs"
        path.write_text(source.replace("BODY", body))
        p = sp.run(["rustc", "--edition=2024", "--emit=metadata", "--out-dir", tmp,
                    *args, str(path)], capture_output=True, text=True)
        print(label, p.stderr)
        assert (p.returncode == 0 if code is None else p.returncode and code in p.stderr)
        print("PASS", label)
