"""Isolated Release variants. Keep product Cargo manifests and sources pristine."""
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile

BASE = "365667dd0b3f24c35bda4a9198f355e7520f56f2"
OUT = Path("target/perf-bin").resolve()


def edit(path, before, after):
    src = path.read_text()
    assert src.count(before) == 1, (path, before)
    path.write_text(src.replace(before, after))


def compile_one(src, name, args, binary):
    dest = OUT/name
    dest.mkdir(parents=True, exist_ok=True)
    target = OUT/"build"
    sp.check_call(["cargo", "build", "--locked", "--release", "--target-dir", target,
                   *args.split()], cwd=src)
    shutil.copy2(target/"release"/binary, dest/Path(binary).name)


def core(root):
    for label, rev in [("T7","b9be2b0"), ("T8","ce2ebc5"), ("T15",BASE)]:
        src = root/label
        unpack(src, rev)
        for feature in ("bench-metrics", "bench-profile"):
            compile_one(src, label+"/"+feature, "-p nos-platform --example core-bench --features "+feature,
                        "examples/core-bench")
    compile_one(src, "T15", "-p nos-platform --example data-bench --features bench-metrics",
                "examples/data-bench")


def unpack(src, rev):
    src.mkdir()
    archive = sp.check_output(["git", "archive", rev, "Cargo.toml", "Cargo.lock", "crates", "tools",
                               *(["products"] if rev!="b9be2b0" else [])])
    sp.run(["tar", "xf", "-", "-C", src], input=archive, check=True)


def runtime(src):
    manifest = src/"products/router/Cargo.toml"
    edit(manifest, '["rt",', '["rt-multi-thread",')
    main = src/"products/router/src/main.rs"
    edit(main, "new_current_thread()", 'new_multi_thread().worker_threads(std::env::var("T15_WORKERS").unwrap().parse().unwrap())')
    compile_one(src, "multi", "-p nos-router", "nos-router")


if __name__=="__main__":
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        root = Path(tmp).resolve()
        if sys.argv[1]=="core":
            core(root)
        else:
            src = root/"exp"
            unpack(src, BASE)
            if sys.argv[1]=="runtime":
                runtime(src)
            else:
                from perf_trace import build
                build(src, edit, compile_one)
