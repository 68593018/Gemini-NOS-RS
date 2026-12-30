"""Build standalone measurement binaries with the existing locked dependencies."""
import json
from pathlib import Path
import subprocess as sp

import sys
import tempfile
import shutil

# Instrument a disposable copy, with a per-thread timer dropped immediately before the guard.
tmp = tempfile.TemporaryDirectory()
root = Path(tmp.name)
for name in ("crates", "products", "tools"):
    shutil.copytree(name, root/name)
for name in ("Cargo.lock", "Cargo.toml"):
    shutil.copy(name, root/name)
data = root/"crates/platform/src/data"
with (data/"mod.rs").open("a") as f:
    f.write("""
thread_local!{static NS:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};}
pub fn read_time()->u64{NS.take()}
struct Timer(std::time::Instant);
impl Drop for Timer {fn drop(&mut self){NS.set(self.0.elapsed().as_nanos() as u64)}}
""")
reader = data/"reader.rs"
guard = "let state = self.read()?;"
assert reader.read_text().count(guard) == 4
reader.write_text(reader.read_text().replace(guard, guard+"let _timer=super::Timer(std::time::Instant::now());"))

for profile in (False, True):
    flags = ["--features", "bench-profile", "--manifest-path", str(root/"Cargo.toml")] if profile else []
    build = sp.check_output(["cargo", "build", "--locked", "--release", "-p", "nos-platform",
                             "--example", "t19-public", "--message-format=json", *flags], text=True)
    files = [f for event in map(json.loads, build.splitlines()) for f in event.get("filenames", [])
             if f.endswith((".rlib", ".so"))]
    args = ["--cfg", "profile"] if profile else []
    for name in ("nos_contract", "nos_platform", "tokio", "serde_json"):
        lib, = [f for f in files if Path(f).name == f"lib{name}.rlib" or
                Path(f).name.startswith(f"lib{name}-")]
        args.extend(["--extern", name+"="+lib])
    binary = "target/t21-profile" if profile else "target/t21-measure"
    sp.run(["rustc", "--edition=2024", "-O", "-Dwarnings", "tools/t21/measure.rs", *args, "-o", binary,
            *sorted({"-Ldependency="+str(Path(f).parent) for f in files})], check=True)

    if profile and "--extended" in sys.argv:
        load = root/"tools/t21/concurrent.rs"
        assert load.read_text().count("const END: u64 = 3000;") == 1
        load.write_text(load.read_text().replace("const END: u64 = 3000;", "const END: u64 = 60000;"))
        sp.run(["rustc", "--edition=2024", "-O", "-Dwarnings", root/"tools/t21/measure.rs", *args,
                "-o", "target/t21-extended",
                *sorted({"-Ldependency="+str(Path(f).parent) for f in files})], check=True)
