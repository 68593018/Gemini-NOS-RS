"""Build A/B binaries in a disposable workspace. The candidate never touches production."""
import json
from pathlib import Path
import shutil
import subprocess as sp
import tempfile


def replace(file, old, new, count=1):
    src = file.read_text()
    assert src.count(old) == count, old
    file.write_text(src.replace(old, new))


def candidate(data):
    f = data/"reader.rs"
    replace(f, "S::Key: Send + Sync,\n        B: OrderedStorage",
            "S::Key: Clone + Send + Sync,\n        B: OrderedStorage")
    replace(f, "limit: usize,", "limit: usize, cursor: Option<&mut Option<S::Key>>,", 2)
    replace(f, "S::Key: Ord + Send + Sync,\n    B: OrderedStorage",
            "S::Key: Ord + Clone + Send + Sync,\n    B: OrderedStorage")
    replace(f, "let mut count = 0;", "let mut count = 0; let mut last = None;")
    replace(f, "count += 1;", "count += 1; last = Some(key);")
    replace(f, "Ok(count)", "if let Some(out) = cursor { *out = last.cloned(); } Ok(count)")
    replace(f, "bounds, limit.get(), &mut visit", "bounds, limit.get(), None, &mut visit")
    replace(f, """self.range((lower, bounds.1), size, |k, v| {
            visit(k, v);
            last = Some(k.clone());
        })?""", "self.1.range((lower, bounds.1), size.get(), Some(&mut last), &mut visit)?")


def instrument(data):
    with (data/"mod.rs").open("a") as f:
        f.write("""
thread_local!{static NS:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};}
pub fn read_time()->u64{NS.take()}
struct Timer(std::time::Instant);
impl Drop for Timer {fn drop(&mut self){NS.set(self.0.elapsed().as_nanos() as u64)}}
""")
    guard = "let state = self.read()?;"
    timer = "let _timer=super::Timer(std::time::Instant::now());"
    for file, count in [("reader.rs",4),("shared.rs",3)]:
        replace(data/file, guard, guard+timer, count)
    replace(data/"subscription.rs", "let state = self.reader.read()?;",
            "let state = self.reader.read()?;"+timer, 2)
    replace(data/"subscription.rs", "drop(state);", "drop(_timer);drop(state);")


def build(root, name, profile):
    flags = ["--features", "bench-profile"] if profile else []
    events = sp.run(["cargo","build","--locked","--release","-p","nos-platform",
                              "--example","t19-public","--message-format=json",*flags],cwd=root,text=True,stdout=sp.PIPE)
    if events.returncode:
        for line in events.stdout.splitlines():
            if "message" in json.loads(line):
                print(json.loads(line)["message"]["rendered"])
        events.check_returncode()
    events = events.stdout
    files = [f for event in map(json.loads,events.splitlines()) for f in event.get("filenames",[])
             if f.endswith((".rlib",".so"))]
    args = ["--cfg","profile"] if profile else []
    for lib in ("nos_platform","nos_contract","tokio"):
        path, = [f for f in files if Path(f).name.startswith(f"lib{lib}-") or Path(f).name==f"lib{lib}.rlib"]
        args.extend(["--extern",lib+"="+path])
    sp.run(["rustc","--edition=2024","-O","-Dwarnings","tools/t22/measure.rs",*args,
            "-o","target/t22-"+name,*sorted({"-Ldependency="+str(Path(f).parent) for f in files})],check=True)


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for folder in ("crates","tools","products"):
        shutil.copytree(folder,root/folder)
    for file in ("Cargo.toml","Cargo.lock"):
        shutil.copy(file,root/file)
    data = root/"crates/platform/src/data"
    build(root,"base",False)
    candidate(data)
    build(root,"last",False)
    sp.run(["cargo","test","--locked","--release","-p","nos-platform","--lib","--test","btree",
            "--test","capabilities","--","--include-ignored"],cwd=root,check=True)
    shutil.copy("crates/platform/src/data/reader.rs",data)
    instrument(data)
    build(root,"profile",True)
    candidate(data)
    build(root,"profile-last",True)
